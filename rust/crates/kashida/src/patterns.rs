//! Built-in kashida pattern sets (`naskh`, `simple`, `nastaliq`) and rasm
//! folding masks, matching `packages/postext/src/measure/rtl/kashidaBuiltins.ts`
//! and `kashidaPatterns.ts` verbatim.

use crate::data::jg;

pub const PRESET_NASKH: u32 = 0;
pub const PRESET_SIMPLE: u32 = 1;
pub const PRESET_NASTALIQ: u32 = 2;

const FORM_ISOLATED: u8 = 1 << 0;
const FORM_INITIAL: u8 = 1 << 1;
const FORM_MEDIAL: u8 = 1 << 2;
const FORM_FINAL: u8 = 1 << 3;

const INIT_MED: u8 = FORM_INITIAL | FORM_MEDIAL;
const FIN_ISO: u8 = FORM_FINAL | FORM_ISOLATED;

struct RasmClass {
    groups: &'static [u8],
    forms: u8,
}

const RASM_CLASSES: &[RasmClass] = &[
    RasmClass { groups: &[jg::BEH, jg::NOON, jg::AFRICAN_NOON, jg::NYA, jg::YEH, jg::FARSI_YEH], forms: INIT_MED },
    RasmClass { groups: &[jg::FEH, jg::AFRICAN_FEH, jg::QAF, jg::AFRICAN_QAF], forms: INIT_MED },
    RasmClass { groups: &[jg::FEH, jg::AFRICAN_FEH], forms: FIN_ISO },
    RasmClass { groups: &[jg::QAF, jg::AFRICAN_QAF], forms: FIN_ISO },
    RasmClass { groups: &[jg::HEH, jg::HEH_GOAL, jg::TEH_MARBUTA, jg::TEH_MARBUTA_GOAL], forms: FIN_ISO },
    RasmClass { groups: &[jg::NOON, jg::AFRICAN_NOON, jg::NYA], forms: FIN_ISO },
    RasmClass { groups: &[jg::YEH, jg::FARSI_YEH, jg::YEH_WITH_TAIL], forms: FIN_ISO },
    RasmClass { groups: &[jg::YEH_BARREE, jg::BURUSHASKI_YEH_BARREE], forms: FIN_ISO },
    RasmClass { groups: &[jg::KAF, jg::GAF], forms: INIT_MED },
];

fn rasm_mask_of(group_id: u8) -> [u128; 4] {
    let mut mask = [0u128; 4];
    for (f, slot) in mask.iter_mut().enumerate() {
        let fbit = 1u8 << f;
        let mut matched: Option<&RasmClass> = None;
        for cls in RASM_CLASSES {
            if (cls.forms & fbit) != 0 && cls.groups.contains(&group_id) {
                matched = Some(cls);
                break;
            }
        }
        match matched {
            None => {
                *slot = 1u128 << group_id;
            }
            Some(cls) if cls.groups[0] == group_id => {
                let mut bits = 0u128;
                for &g in cls.groups {
                    bits |= 1u128 << g;
                }
                *slot = bits;
            }
            Some(_) => {}
        }
    }
    mask
}

#[derive(Clone, Copy)]
enum TokenSpec {
    Any,
    Tatweel,
    Groups(&'static [u8]),
}

#[derive(Clone, Copy)]
pub enum Weight {
    Suppress,
    Score { base: i32, min: i32 },
}

struct RuleSpec {
    floor: usize,
    leading: bool,
    trailing: bool,
    gap: usize,
    weight: Weight,
    tokens: &'static [TokenSpec],
}

#[derive(Clone, Copy)]
pub enum CompiledToken {
    Any,
    Tatweel,
    Mask([u128; 4]),
}

pub struct CompiledRule {
    pub floor: usize,
    pub leading: bool,
    pub trailing: bool,
    pub gap: usize,
    pub weight: Weight,
    pub len: usize,
    pub tokens: [CompiledToken; 4],
}

const fn g(groups: &'static [u8]) -> TokenSpec {
    TokenSpec::Groups(groups)
}

const fn score(base: i32, min: i32) -> Weight {
    Weight::Score { base, min }
}

const NASKH_RULES: &[RuleSpec] = &[
    // [:4:] @Beh 9\6 @Tah
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(9, 6),
        tokens: &[g(&[jg::BEH]), g(&[jg::TAH])],
    },
    // [:4:] @Beh 6\3 {@Alef @Meem @Noon @Heh}
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(6, 3),
        tokens: &[g(&[jg::BEH]), g(&[jg::ALEF, jg::MEEM, jg::NOON, jg::HEH])],
    },
    // [:4:] @Beh 3\0 {@Hah @Dal @Reh @Lam}
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(3, 0),
        tokens: &[g(&[jg::BEH]), g(&[jg::HAH, jg::DAL, jg::REH, jg::LAM])],
    },
    // [:4:] @Hah 9\6 @Tah
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(9, 6),
        tokens: &[g(&[jg::HAH]), g(&[jg::TAH])],
    },
    // [:4:] @Hah 3\0 {@Alef @Hah @Dal @Reh @Ain @Kaf @Lam @Meem @Noon @Heh @Waw}
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(3, 0),
        tokens: &[
            g(&[jg::HAH]),
            g(&[jg::ALEF, jg::HAH, jg::DAL, jg::REH, jg::AIN, jg::KAF, jg::LAM, jg::MEEM, jg::NOON, jg::HEH, jg::WAW]),
        ],
    },
    // [:4:] @Ain 9\6 @Tah
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(9, 6),
        tokens: &[g(&[jg::AIN]), g(&[jg::TAH])],
    },
    // [:4:] @Ain 3\0 {@Alef @Hah @Dal @Reh @Ain @Lam @Meem @Noon @Heh}
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(3, 0),
        tokens: &[
            g(&[jg::AIN]),
            g(&[jg::ALEF, jg::HAH, jg::DAL, jg::REH, jg::AIN, jg::LAM, jg::MEEM, jg::NOON, jg::HEH]),
        ],
    },
    // [:4:] {@Seen @Sad @Tah} 6\3 {@Alef @Beh @Reh @Seen @Sad @Tah @Kaf @Lam @Noon}
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(6, 3),
        tokens: &[
            g(&[jg::SEEN, jg::SAD, jg::TAH]),
            g(&[jg::ALEF, jg::BEH, jg::REH, jg::SEEN, jg::SAD, jg::TAH, jg::KAF, jg::LAM, jg::NOON]),
        ],
    },
    // [:4:] {@Seen @Sad @Tah} 3\0 {@Hah @Dal @Ain @Feh @Qaf @Meem @Heh @Waw}
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(3, 0),
        tokens: &[
            g(&[jg::SEEN, jg::SAD, jg::TAH]),
            g(&[jg::HAH, jg::DAL, jg::AIN, jg::FEH, jg::QAF, jg::MEEM, jg::HEH, jg::WAW]),
        ],
    },
    // [:4:] @Feh 9\6 @Tah
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(9, 6),
        tokens: &[g(&[jg::FEH]), g(&[jg::TAH])],
    },
    // [:4:] @Feh 6\3 @Alef
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(6, 3),
        tokens: &[g(&[jg::FEH]), g(&[jg::ALEF])],
    },
    // [:4:] @Feh 3\0 {@Hah @Dal @Reh @Ain @Lam @Meem @Waw}
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(3, 0),
        tokens: &[g(&[jg::FEH]), g(&[jg::HAH, jg::DAL, jg::REH, jg::AIN, jg::LAM, jg::MEEM, jg::WAW])],
    },
    // [:4:] @Meem 6\3 {@Tah @Dal @Reh}
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(6, 3),
        tokens: &[g(&[jg::MEEM]), g(&[jg::TAH, jg::DAL, jg::REH])],
    },
    // [:4:] @Meem 3\0 {@Alef @Hah @Ain @Kaf @Lam @Meem @Noon @Heh @Waw}
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(3, 0),
        tokens: &[
            g(&[jg::MEEM]),
            g(&[jg::ALEF, jg::HAH, jg::AIN, jg::KAF, jg::LAM, jg::MEEM, jg::NOON, jg::HEH, jg::WAW]),
        ],
    },
    // [:4:] @Heh 6\3 @Beh
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(6, 3),
        tokens: &[g(&[jg::HEH]), g(&[jg::BEH])],
    },
    // [:4:] @Heh 3\0 {@Alef @Seen @Reh @Dal @Lam @Heh}
    RuleSpec {
        floor: 4,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(3, 0),
        tokens: &[g(&[jg::HEH]), g(&[jg::ALEF, jg::SEEN, jg::REH, jg::DAL, jg::LAM, jg::HEH])],
    },
    // * 9 @Heh .
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: true,
        gap: 1,
        weight: score(9, 9),
        tokens: &[TokenSpec::Any, g(&[jg::HEH])],
    },
    // ! {@Hah @Sad @Ain @Waw}
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: false,
        gap: 0,
        weight: Weight::Suppress,
        tokens: &[g(&[jg::HAH, jg::SAD, jg::AIN, jg::WAW])],
    },
    // ! {@Feh @Qaf @Yeh @Yeh_Barree} .
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: true,
        gap: 0,
        weight: Weight::Suppress,
        tokens: &[g(&[jg::FEH, jg::QAF, jg::YEH, jg::YEH_BARREE])],
    },
    // {@Kaf @Lam} !
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: false,
        gap: 1,
        weight: Weight::Suppress,
        tokens: &[g(&[jg::KAF, jg::LAM])],
    },
    // . @Beh 2 @Beh {@Beh @Seen}
    RuleSpec {
        floor: 2,
        leading: true,
        trailing: false,
        gap: 1,
        weight: score(2, 2),
        tokens: &[g(&[jg::BEH]), g(&[jg::BEH]), g(&[jg::BEH, jg::SEEN])],
    },
    // . @Beh 6 @Beh {@Noon @Reh} .
    RuleSpec {
        floor: 2,
        leading: true,
        trailing: true,
        gap: 1,
        weight: score(6, 6),
        tokens: &[g(&[jg::BEH]), g(&[jg::BEH]), g(&[jg::NOON, jg::REH])],
    },
    // . @Beh ! @Beh @Beh {@Reh @Noon} .
    RuleSpec {
        floor: 2,
        leading: true,
        trailing: true,
        gap: 1,
        weight: Weight::Suppress,
        tokens: &[g(&[jg::BEH]), g(&[jg::BEH]), g(&[jg::BEH]), g(&[jg::REH, jg::NOON])],
    },
];

const SIMPLE_RULES: &[RuleSpec] = &[
    // 3 * .
    RuleSpec { floor: 2, leading: false, trailing: true, gap: 0, weight: score(3, 3), tokens: &[TokenSpec::Any] },
    // 4 {@Waw @Ain @Qaf @Feh} .
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: true,
        gap: 0,
        weight: score(4, 4),
        tokens: &[g(&[jg::WAW, jg::AIN, jg::QAF, jg::FEH])],
    },
    // 5 @Beh {@Reh @Yeh @Yeh_Barree} .
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: true,
        gap: 0,
        weight: score(5, 5),
        tokens: &[g(&[jg::BEH]), g(&[jg::REH, jg::YEH, jg::YEH_BARREE])],
    },
    // 6 {@Alef @Tah @Lam @Kaf @Gaf} .
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: true,
        gap: 0,
        weight: score(6, 6),
        tokens: &[g(&[jg::ALEF, jg::TAH, jg::LAM, jg::KAF, jg::GAF])],
    },
    // 7 {@Heh @Dal} .
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: true,
        gap: 0,
        weight: score(7, 7),
        tokens: &[g(&[jg::HEH, jg::DAL])],
    },
    // {@Seen @Sad} 8 *
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: false,
        gap: 1,
        weight: score(8, 8),
        tokens: &[g(&[jg::SEEN, jg::SAD]), TokenSpec::Any],
    },
    // @Tatweel 9
    RuleSpec { floor: 2, leading: false, trailing: false, gap: 1, weight: score(9, 9), tokens: &[TokenSpec::Tatweel] },
    // @Lam ! @Alef
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: false,
        gap: 1,
        weight: Weight::Suppress,
        tokens: &[g(&[jg::LAM]), g(&[jg::ALEF])],
    },
];

const NASTALIQ_EXTRA_RULES: &[RuleSpec] = &[
    // * 6\3 @Heh .
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: true,
        gap: 1,
        weight: score(6, 3),
        tokens: &[TokenSpec::Any, g(&[jg::HEH])],
    },
    // @Seen 9
    RuleSpec { floor: 2, leading: false, trailing: false, gap: 1, weight: score(9, 9), tokens: &[g(&[jg::SEEN])] },
    // {@Kaf @Lam} !
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: false,
        gap: 1,
        weight: Weight::Suppress,
        tokens: &[g(&[jg::KAF, jg::LAM])],
    },
    // . @Beh !
    RuleSpec { floor: 2, leading: true, trailing: false, gap: 1, weight: Weight::Suppress, tokens: &[g(&[jg::BEH])] },
    // ! {@Ain @Feh @Qaf @Tah @Hah @Sad @Waw}
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: false,
        gap: 0,
        weight: Weight::Suppress,
        tokens: &[g(&[jg::AIN, jg::FEH, jg::QAF, jg::TAH, jg::HAH, jg::SAD, jg::WAW])],
    },
    // ! @Heh *
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: false,
        gap: 0,
        weight: Weight::Suppress,
        tokens: &[g(&[jg::HEH]), TokenSpec::Any],
    },
    // ! {@Yeh @Yeh_Barree} .
    RuleSpec {
        floor: 2,
        leading: false,
        trailing: true,
        gap: 0,
        weight: Weight::Suppress,
        tokens: &[g(&[jg::YEH, jg::YEH_BARREE])],
    },
];

fn compile_spec(spec: &RuleSpec) -> CompiledRule {
    let mut tokens = [CompiledToken::Any; 4];
    for (k, tok) in spec.tokens.iter().enumerate() {
        tokens[k] = match tok {
            TokenSpec::Any => CompiledToken::Any,
            TokenSpec::Tatweel => CompiledToken::Tatweel,
            TokenSpec::Groups(ids) => {
                let mut combined = [0u128; 4];
                for &id in *ids {
                    let m = rasm_mask_of(id);
                    for f in 0..4 {
                        combined[f] |= m[f];
                    }
                }
                CompiledToken::Mask(combined)
            }
        };
    }
    CompiledRule {
        floor: spec.floor,
        leading: spec.leading,
        trailing: spec.trailing,
        gap: spec.gap,
        weight: spec.weight,
        len: spec.tokens.len(),
        tokens,
    }
}

pub fn compile_preset(preset_id: u32) -> Vec<CompiledRule> {
    match preset_id {
        PRESET_NASKH => NASKH_RULES.iter().map(compile_spec).collect(),
        PRESET_SIMPLE => SIMPLE_RULES.iter().map(compile_spec).collect(),
        PRESET_NASTALIQ => NASKH_RULES.iter().chain(NASTALIQ_EXTRA_RULES.iter()).map(compile_spec).collect(),
        _ => Vec::new(),
    }
}
