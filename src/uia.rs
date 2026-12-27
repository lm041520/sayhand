//! On-demand, read-only Windows UI Automation anchor helper.
//! Only queried as a fallback after an unmoved click or right-click popup so the vision model
//! gets exact control centers in screenshot coordinates while still moving the real mouse itself.
use crate::frame::Frame;
use std::sync::mpsc;
use std::time::Duration;
use windows::Win32::Foundation::POINT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, TreeScope_Subtree, UIA_ButtonControlTypeId,
    UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId, UIA_EditControlTypeId, UIA_HyperlinkControlTypeId,
    UIA_ListItemControlTypeId, UIA_MenuItemControlTypeId, UIA_RadioButtonControlTypeId, UIA_SplitButtonControlTypeId,
    UIA_TabItemControlTypeId, UIA_TreeItemControlTypeId,
};

#[derive(Debug, Clone)]
pub struct Anchor {
    pub kind: &'static str,
    pub name: String,
    /// Desktop pixel center (x, y).
    pub center: (i32, i32),
}

fn kind_name(id: i32) -> Option<&'static str> {
    match id {
        x if x == UIA_ButtonControlTypeId.0 => Some("Button"),
        x if x == UIA_MenuItemControlTypeId.0 => Some("MenuItem"),
        x if x == UIA_TabItemControlTypeId.0 => Some("Tab"),
        x if x == UIA_HyperlinkControlTypeId.0 => Some("Link"),
        x if x == UIA_EditControlTypeId.0 => Some("Edit"),
        x if x == UIA_ListItemControlTypeId.0 => Some("Item"),
        x if x == UIA_TreeItemControlTypeId.0 => Some("TreeItem"),
        x if x == UIA_CheckBoxControlTypeId.0 => Some("CheckBox"),
        x if x == UIA_RadioButtonControlTypeId.0 => Some("Radio"),
        x if x == UIA_ComboBoxControlTypeId.0 => Some("ComboBox"),
        x if x == UIA_SplitButtonControlTypeId.0 => Some("SplitButton"),
        _ => None,
    }
}

fn clip(s: &str, max: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= max {
        return s;
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn collect_near(at: (i32, i32), radius: i32) -> Vec<Anchor> {
    let mut out = Vec::new();
    unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        let ok_com = init.is_ok();
        let res = (|| -> windows::core::Result<()> {
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let hit = uia.ElementFromPoint(POINT { x: at.0, y: at.1 })?;
            let walker = uia.ControlViewWalker()?;
            // Walk up 2 levels to cover surrounding toolbar / popup menu / dialog container.
            let mut root: IUIAutomationElement = hit;
            for _ in 0..2 {
                if let Ok(p) = walker.GetParentElement(&root) {
                    if let Ok(rect) = p.CurrentBoundingRectangle() {
                        let w = rect.right - rect.left;
                        let h = rect.bottom - rect.top;
                        if w > 0 && h > 0 && w <= 1600 && h <= 1100 {
                            root = p;
                            continue;
                        }
                    }
                }
                break;
            }
            let cond = uia.CreateTrueCondition()?;
            let arr = root.FindAll(TreeScope_Subtree, &cond)?;
            let count = arr.Length()?.min(180);
            for i in 0..count {
                let Ok(el) = arr.GetElement(i) else { continue };
                if el.CurrentIsOffscreen().is_ok_and(|b| b.as_bool()) {
                    continue;
                }
                let Ok(ct) = el.CurrentControlType() else { continue };
                let Some(kind) = kind_name(ct.0) else { continue };
                let Ok(rect) = el.CurrentBoundingRectangle() else { continue };
                let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
                if w < 6 || h < 6 || w > 900 || h > 400 {
                    continue;
                }
                let cx = (rect.left + rect.right) / 2;
                let cy = (rect.top + rect.bottom) / 2;
                if (cx - at.0).abs() > radius || (cy - at.1).abs() > radius {
                    continue;
                }
                let name = el.CurrentName().map(|b| String::from_utf16_lossy(&b)).unwrap_or_default();
                let name = clip(&name, 28);
                if name.is_empty() {
                    continue;
                }
                out.push(Anchor { kind, name, center: (cx, cy) });
            }
            Ok(())
        })();
        let _ = res;
        if ok_com {
            CoUninitialize();
        }
    }
    out.sort_by_key(|a| {
        let dx = (a.center.0 - at.0) as i64;
        let dy = (a.center.1 - at.1) as i64;
        dx * dx + dy * dy
    });
    // Deduplicate identical (name, close center) entries.
    let mut unique: Vec<Anchor> = Vec::new();
    for a in out {
        if !unique.iter().any(|u| u.name == a.name && (u.center.0 - a.center.0).abs() <= 10 && (u.center.1 - a.center.1).abs() <= 10) {
            unique.push(a);
            if unique.len() >= 12 {
                break;
            }
        }
    }
    unique
}

/// Query nearby interactive UI controls with a strict 120 ms ceiling, formatted in screenshot coordinates.
pub fn nearby_hint(desktop_pt: (i32, i32), frame: &Frame, sent: (u32, u32)) -> String {
    if cfg!(test) {
        return String::new();
    }
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(collect_near(desktop_pt, 320));
    });
    let Ok(anchors) = rx.recv_timeout(Duration::from_millis(120)) else {
        return String::new();
    };
    format_anchors(&anchors, frame, sent)
}

fn format_anchors(anchors: &[Anchor], frame: &Frame, sent: (u32, u32)) -> String {
    let mut lines = Vec::new();
    for a in anchors {
        let (x, y) = frame.from_desktop(a.center.0 as f32, a.center.1 as f32, sent);
        if x >= 0 && y >= 0 && x < sent.0 as i32 && y < sent.1 as i32 {
            lines.push(format!("- [{}] {:?} at ({x}, {y})", a.kind, a.name));
        }
    }
    if lines.is_empty() {
        return String::new();
    }
    format!(
        "\nNearby clickable UI controls (in current screenshot coords; use mouse to click if helpful):\n{}",
        lines.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_anchors_in_screenshot_coords() {
        let frame = Frame { x: 0, y: 0, display: 0, ..Frame::new(2560, 1440, vec![0; 2560 * 1440 * 4]) };
        let anchors = vec![
            Anchor { kind: "MenuItem", name: "新建".into(), center: (1280, 720) },
            Anchor { kind: "Button", name: "超出屏幕".into(), center: (4000, 720) },
        ];
        let text = format_anchors(&anchors, &frame, (1280, 720));
        assert!(text.contains("[MenuItem] \"新建\" at (640, 360)"));
        assert!(!text.contains("超出屏幕"));
    }
}
