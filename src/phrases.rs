//! Small fixed phrase checks that must work instantly and without asking a model.

fn clean(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// The whole utterance is a plain yes. Anything longer or mixed does not count.
pub fn is_confirm(utterance: &str) -> bool {
    let c = clean(utterance);
    let c = c.trim_start_matches(['嗯', '好', '对', '我', '是', '的']);
    c.strip_prefix("确认").is_some_and(|r| {
        matches!(r, "" | "确认" | "吧" | "了" | "好了" | "可以" | "没问题" | "发送" | "发吧" | "发" | "删除" | "删吧" | "提交" | "执行" | "操作")
    })
}

/// Natural spoken approval for desktop confirmation prompts (e.g. "可以", "可以做", "没问题", "同意").
pub fn is_confirm_intent(utterance: &str) -> bool {
    if is_confirm(utterance) {
        return true;
    }
    if is_refusal(utterance) {
        return false;
    }
    let c = clean(utterance).to_lowercase();
    if c.is_empty() || c.chars().count() > 10 {
        return false;
    }
    if ["吗", "呢", "不", "别", "先", "等", "一下", "什么", "哪里", "为什么", "怎么"].iter().any(|w| c.contains(w)) {
        return false;
    }
    let core = c
        .trim_start_matches(['嗯', '好', '对', '行', '哦', '啊', '那', '就', '我', '是', '的', '都'])
        .trim_end_matches(['吧', '啊', '呀', '哦', '了', '的', '呢']);
    matches!(
        c.as_str(),
        "好" | "好的" | "好啊" | "好吧" | "行" | "行啊" | "行吧" | "对" | "嗯" | "嗯嗯" | "ok" | "yes" | "yep" | "sure" | "go"
    ) || matches!(
        core,
        "确认" | "确定" | "可以" | "可以做" | "可以执行" | "没问题" | "同意" | "允许" | "通过" | "准了" | "执行" | "开始" | "做" | "发" | "发送" | "删" | "删除" | "提交" | "继续" | "ok" | "yes"
    )
}

pub fn is_refusal(utterance: &str) -> bool {
    let c = clean(utterance);
    ["不确认", "别", "不要", "不用", "取消", "算了", "不行", "先不", "不发", "不删", "停"].iter().any(|p| c.contains(p))
}

/// The whole utterance only says stop.
pub fn is_stop(utterance: &str) -> bool {
    let c = clean(utterance);
    let c = c.trim_end_matches(['吧', '啊', '了']);
    matches!(c, "停" | "停停" | "停下" | "停下来" | "停止" | "停一下" | "别动" | "取消" | "快停" | "住手" | "先停" | "先停一下")
}

/// The whole utterance only says the task is over.
pub fn is_finished(utterance: &str) -> bool {
    let c = clean(utterance);
    matches!(c.as_str(), "好了" | "可以了" | "行了" | "就这样" | "就这样吧" | "没事了" | "谢谢" | "好了谢谢" | "可以了谢谢" | "搞定")
}

/// Only the tail of a sentence, a sound or punctuation: whoever acted on the words before it was not too early.
pub fn is_tail(words: &str) -> bool {
    words.chars().filter(|c| c.is_alphanumeric()).all(|c| "吧了啊呢哦嗯呀嘛啦哈呃额".contains(c))
}

/// Very short ambient filler/chatter that should not cancel an actively thinking or executing vision request.
pub fn is_chatter_filler(utterance: &str) -> bool {
    let c = clean(utterance);
    let len = c.chars().count();
    if len == 0 {
        return true;
    }
    if is_stop(utterance) || is_confirm(utterance) || is_finished(utterance) {
        return false;
    }
    if is_tail(&c) && len <= 4 {
        return true;
    }
    matches!(c.as_str(), "那个" | "这个" | "然后" | "就是" | "哈哈" | "哈哈哈" | "哎" | "哎呀" | "喂" | "嗯嗯" | "哦哦" | "啊啊")
}

/// True when a short standalone utterance (no multi-step conjunction) can finish cleanly right after a quick action.
pub fn is_standalone_short(utterance: &str, max_chars: usize) -> bool {
    let c = clean(utterance);
    let len = c.chars().count();
    len > 0
        && len <= max_chars
        && !["然后", "接着", "再", "并且", "顺便", "打开", "搜", "查", "画", "写", "点", "发", "删", "改", "新建", "关闭"]
            .iter()
            .any(|w| c.contains(w))
}

const CUES: [&str; 15] =
    ["不对", "不是", "错了", "算了", "等等", "等一下", "等下", "先别", "别点", "别动", "停一下", "停下", "取消", "不要", "说错"];

/// Did the newest `added` bytes of `heard` complete a phrase that may turn the request around?
pub fn turned_around(heard: &str, added: usize) -> bool {
    let old = heard.len().saturating_sub(added);
    CUES.iter().any(|c| {
        heard.match_indices(c).any(|(p, _)| {
            if p + c.len() <= old {
                return false;
            }
            // Do not treat rhetorical questions ("是不是", "要不要") as changing one's mind.
            let before = heard[..p].chars().next_back();
            !((*c == "不是" && before == Some('是')) || (*c == "不要" && before == Some('要')))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirm_is_strict() {
        for s in ["确认", "确认。", "嗯，确认", "我确认", "确认，确认", "好的，确认发送。"] {
            assert!(is_confirm(s), "{s}");
        }
        for s in ["不确认", "先别确认", "确认一下地址对不对", "你确认过了吗", "他说要确认", "好的", "", "确认不了"] {
            assert!(!is_confirm(s), "{s}");
        }
        assert!(is_refusal("不确认") && is_refusal("算了吧") && !is_refusal("确认"));
        for s in ["确认", "可以", "可以做", "好的，可以", "没问题", "行吧", "同意", "发吧", "确定", "OK"] {
            assert!(is_confirm_intent(s), "should confirm: {s}");
        }
        for s in ["不可以", "不行", "先别发", "等一下", "可以吗", "确认一下再说", "算了", "不要"] {
            assert!(!is_confirm_intent(s), "should not confirm: {s}");
        }
        assert!(!turned_around("你下面是不是也都打开了一个东西", "你下面是不是也都打开了一个东西".len()));
        assert!(!turned_around("要不要先看看这个", "要不要先看看这个".len()));
        assert!(turned_around("不是这个，点右边", "不是这个，点右边".len()));
        assert!(turned_around("不要点发送", "不要点发送".len()));
    }

    #[test]
    fn stop_and_finish_need_the_whole_utterance() {
        assert!(is_stop("停！") && is_stop("停下来吧。") && !is_stop("停车场在哪") && !is_stop("把音乐停了再打开"));
        assert!(is_finished("好了，谢谢。") && !is_finished("好了然后打开计算器"));
    }

    #[test]
    fn the_tail_of_a_sentence_says_nothing_new() {
        assert!(is_tail("") && is_tail(" ") && is_tail("。") && is_tail("吧。") && is_tail("了啊"));
        assert!(!is_tail("别") && !is_tail("吧，再打开") && !is_tail("ok"));
        assert!(is_chatter_filler("嗯。") && is_chatter_filler("那个") && is_chatter_filler("哈哈"));
        assert!(!is_chatter_filler("停") && !is_chatter_filler("打开浏览器") && !is_chatter_filler("返回桌面"));
        assert!(is_standalone_short("返回桌面。", 10) && is_standalone_short("把这个房子清除。", 14));
        assert!(!is_standalone_short("返回桌面然后打开浏览器", 14));
    }

    #[test]
    fn corrections_fire_once() {
        let h = "打开记事本，哦不对";
        assert!(turned_around(h, "对".len()));
        assert!(!turned_around("打开记事本，哦不对，打开", "打开".len()), "already handled");
        assert!(!turned_around("打开记事本", "本".len()));
    }
}
