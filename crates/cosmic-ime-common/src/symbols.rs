#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolCategory {
    Emoji,
    Kaomoji,
    MathArrow,
    Circled,
}

impl SymbolCategory {
    pub const ALL: &'static [SymbolCategory] = &[
        SymbolCategory::Emoji,
        SymbolCategory::Kaomoji,
        SymbolCategory::MathArrow,
        SymbolCategory::Circled,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SymbolCategory::Emoji => "常用 Emoji",
            SymbolCategory::Kaomoji => "颜文字",
            SymbolCategory::MathArrow => "数学与箭头",
            SymbolCategory::Circled => "序号与标点",
        }
    }
}

pub struct SymbolEntry {
    pub symbol: &'static str,
    pub keywords: &'static str,
}

pub fn symbols_for(cat: SymbolCategory) -> &'static [SymbolEntry] {
    match cat {
        SymbolCategory::Emoji => &[
            SymbolEntry { symbol: "😀", keywords: "xiao 笑 开心" },
            SymbolEntry { symbol: "😂", keywords: "xiaoku 笑哭 哈哈" },
            SymbolEntry { symbol: "🥹", keywords: "gandong 感动" },
            SymbolEntry { symbol: "😊", keywords: "weixiao 微笑" },
            SymbolEntry { symbol: "🤔", keywords: "sikao 思考 疑惑" },
            SymbolEntry { symbol: "😎", keywords: "ku 酷 墨镜" },
            SymbolEntry { symbol: "😭", keywords: "ku 哭 难过" },
            SymbolEntry { symbol: "😅", keywords: "liuhan 流汗 尴尬" },
            SymbolEntry { symbol: "👍", keywords: "zan 赞 好的 ok" },
            SymbolEntry { symbol: "👎", keywords: "cai 踩" },
            SymbolEntry { symbol: "👌", keywords: "ok 可以" },
            SymbolEntry { symbol: "🙏", keywords: "xiexie 谢谢 拜托" },
            SymbolEntry { symbol: "🎉", keywords: "qingzhu 庆祝 撒花" },
            SymbolEntry { symbol: "🔥", keywords: "huo 火 热门" },
            SymbolEntry { symbol: "🚀", keywords: "huojian 火箭 发布" },
            SymbolEntry { symbol: "⚡", keywords: "shandian 闪电 快" },
            SymbolEntry { symbol: "✅", keywords: "dui 对 完成 check" },
            SymbolEntry { symbol: "❌", keywords: "cuo 错 失败" },
            SymbolEntry { symbol: "⚠️", keywords: "jinggao 警告 warn" },
            SymbolEntry { symbol: "💡", keywords: "linggan 灵感 提示" },
            SymbolEntry { symbol: "🐛", keywords: "bug 虫子" },
            SymbolEntry { symbol: "🔧", keywords: "xiufu 修复 工具" },
            SymbolEntry { symbol: "📦", keywords: "bao 打包 package" },
            SymbolEntry { symbol: "📝", keywords: "biji 笔记 文档" },
            SymbolEntry { symbol: "🔒", keywords: "suo 锁 安全" },
            SymbolEntry { symbol: "❤️", keywords: "xin 心 爱" },
            SymbolEntry { symbol: "⭐", keywords: "xing 星 收藏" },
            SymbolEntry { symbol: "☕", keywords: "kafei 咖啡" },
        ],
        SymbolCategory::Kaomoji => &[
            SymbolEntry { symbol: "(￣▽￣)ノ", keywords: "hi 招呼" },
            SymbolEntry { symbol: "ヽ(✿ﾟ▽ﾟ)ノ", keywords: "kaixin 开心" },
            SymbolEntry { symbol: "(ง •̀_•́)ง", keywords: "jiayou 加油" },
            SymbolEntry { symbol: "¯\\_(ツ)_/¯", keywords: "wunai 无奈 摊手" },
            SymbolEntry { symbol: "(╯°□°）╯︵ ┻━┻", keywords: "xianzhuo 掀桌" },
            SymbolEntry { symbol: "┬─┬ノ( º _ ºノ)", keywords: "fanghui 放回" },
            SymbolEntry { symbol: "(・_・;)", keywords: "ganga 尴尬" },
            SymbolEntry { symbol: "(｡•́︿•̀｡)", keywords: "weiqu 委屈" },
            SymbolEntry { symbol: "(づ｡◕‿‿◕｡)づ", keywords: "baobao 抱抱" },
            SymbolEntry { symbol: "ヾ(≧▽≦*)o", keywords: "huanhu 欢呼" },
            SymbolEntry { symbol: "(╬▔皿▔)╯", keywords: "shengqi 生气" },
            SymbolEntry { symbol: "(=^･ω･^=)", keywords: "mao 猫" },
        ],
        SymbolCategory::MathArrow => &[
            SymbolEntry { symbol: "→", keywords: "you 右 箭头 arrow" },
            SymbolEntry { symbol: "←", keywords: "zuo 左 箭头" },
            SymbolEntry { symbol: "↑", keywords: "shang 上 箭头" },
            SymbolEntry { symbol: "↓", keywords: "xia 下 箭头" },
            SymbolEntry { symbol: "↔", keywords: "shuangxiang 双向" },
            SymbolEntry { symbol: "⇒", keywords: "tuichu 推出" },
            SymbolEntry { symbol: "≠", keywords: "budeng 不等于" },
            SymbolEntry { symbol: "≈", keywords: "yuedeng 约等于" },
            SymbolEntry { symbol: "≤", keywords: "xiaoyudeng 小于等于" },
            SymbolEntry { symbol: "≥", keywords: "dayudeng 大于等于" },
            SymbolEntry { symbol: "±", keywords: "zhengfu 正负" },
            SymbolEntry { symbol: "×", keywords: "cheng 乘" },
            SymbolEntry { symbol: "÷", keywords: "chu 除" },
            SymbolEntry { symbol: "∞", keywords: "wuqiong 无穷" },
            SymbolEntry { symbol: "√", keywords: "genhao 根号 勾" },
            SymbolEntry { symbol: "∑", keywords: "qiuhe 求和" },
            SymbolEntry { symbol: "π", keywords: "pi 圆周率" },
            SymbolEntry { symbol: "°", keywords: "du 度" },
            SymbolEntry { symbol: "℃", keywords: "sheshidu 摄氏度" },
            SymbolEntry { symbol: "Ω", keywords: "oumu 欧姆" },
        ],
        SymbolCategory::Circled => &[
            SymbolEntry { symbol: "①", keywords: "1 一" },
            SymbolEntry { symbol: "②", keywords: "2 二" },
            SymbolEntry { symbol: "③", keywords: "3 三" },
            SymbolEntry { symbol: "④", keywords: "4 四" },
            SymbolEntry { symbol: "⑤", keywords: "5 五" },
            SymbolEntry { symbol: "⑥", keywords: "6 六" },
            SymbolEntry { symbol: "⑦", keywords: "7 七" },
            SymbolEntry { symbol: "⑧", keywords: "8 八" },
            SymbolEntry { symbol: "⑨", keywords: "9 九" },
            SymbolEntry { symbol: "⑩", keywords: "10 十" },
            SymbolEntry { symbol: "「", keywords: "yinhao 引号" },
            SymbolEntry { symbol: "」", keywords: "yinhao 引号" },
            SymbolEntry { symbol: "『", keywords: "yinhao 引号" },
            SymbolEntry { symbol: "』", keywords: "yinhao 引号" },
            SymbolEntry { symbol: "【", keywords: "kuohao 括号" },
            SymbolEntry { symbol: "】", keywords: "kuohao 括号" },
            SymbolEntry { symbol: "—", keywords: "pozhehao 破折号" },
            SymbolEntry { symbol: "…", keywords: "shenglve 省略号" },
            SymbolEntry { symbol: "·", keywords: "zhongdian 中点" },
            SymbolEntry { symbol: "§", keywords: "zhangjie 章节" },
        ],
    }
}
