//! 数据驱动层（§22.5）：RON 加载 + 资源填充占位。
//! 设计原则：改数值不改代码；data/*.ron 是未来填充资源的唯一入口。
//! KEY_ITEMS 对应 §3.3 物品总表，未给数值处留占位（由 RON 覆盖）。

use crate::types::{ItemCategory, ItemId};
use std::path::Path;

/// §3.3 关键物品目录：(id, 名称, 类别, 单位质量 kg)
/// 这是「资源填充位」——RON 文件可覆盖任意字段；缺省则回落到此表。
pub const KEY_ITEMS: &[(&str, &str, ItemCategory, f32)] = &[
    ("water", "水", ItemCategory::Consumable, 1.0),
    ("food", "口粮", ItemCategory::Consumable, 1.0),
    ("egg", "蛋", ItemCategory::Consumable, 0.06),
    ("milk", "奶", ItemCategory::Consumable, 1.0),
    ("wool", "羊毛", ItemCategory::Animal, 1.0),
    ("meat", "肉", ItemCategory::Consumable, 1.0), // 预留 M6 后屠宰
    ("leather", "皮革", ItemCategory::Animal, 1.0), // 预留
    ("straw", "秸秆", ItemCategory::Agricultural, 1.0),
    ("herb", "药草", ItemCategory::Agricultural, 1.0),
    ("pyrethrum", "除虫菊", ItemCategory::Agricultural, 1.0),
    ("oil", "油料", ItemCategory::Agricultural, 1.0),
    ("fiber", "纤维", ItemCategory::Agricultural, 1.0),
    ("compost", "堆肥", ItemCategory::Agricultural, 1.0),
    ("bio_fertilizer", "生物肥料", ItemCategory::Agricultural, 1.0),
    ("fertilizer", "化肥", ItemCategory::Agricultural, 1.0),
    ("bio_pesticide", "生物农药", ItemCategory::Agricultural, 1.0),
    ("feed", "饲料", ItemCategory::Animal, 1.0),
    ("feed_fortified", "强化饲料", ItemCategory::Animal, 1.0),
    ("feed_additive", "饲料添加剂", ItemCategory::Bio, 1.0),
    ("manure", "粪肥", ItemCategory::Animal, 1.0),
    ("metal_ore", "金属矿", ItemCategory::Industrial, 1.0),
    ("concentrate", "精矿", ItemCategory::Industrial, 1.0),
    ("iron", "铁", ItemCategory::Industrial, 1.0),
    ("steel_l1", "低碳钢", ItemCategory::Industrial, 1.0),
    ("steel_l2", "中碳钢", ItemCategory::Industrial, 1.0),
    ("steel_l3", "高碳钢", ItemCategory::Industrial, 1.0),
    ("steel_l4", "特种钢", ItemCategory::Industrial, 1.0),
    ("aluminum", "铝", ItemCategory::Industrial, 1.0),
    ("copper", "铜", ItemCategory::Industrial, 1.0),
    ("titanium", "钛", ItemCategory::Industrial, 1.0),
    ("mineral", "矿物", ItemCategory::Industrial, 1.0),
    ("coal", "煤", ItemCategory::Industrial, 1.0),
    ("coke", "焦炭", ItemCategory::Industrial, 1.0),
    ("limestone", "石灰石", ItemCategory::Industrial, 1.0),
    ("sulfur", "硫磺", ItemCategory::Industrial, 1.0),
    ("bauxite", "铝土矿", ItemCategory::Industrial, 1.0),
    ("silica_sand", "硅砂", ItemCategory::Industrial, 1.0),
    ("phosphate", "磷矿", ItemCategory::Industrial, 1.0),
    ("lithium_ore", "锂矿", ItemCategory::Industrial, 1.0),
    ("ilmenite", "钛铁矿", ItemCategory::Industrial, 1.0),
    ("chromite", "铬矿", ItemCategory::Industrial, 1.0),
    ("nickel_ore", "镍矿", ItemCategory::Industrial, 1.0),
    ("rare_earth", "稀土", ItemCategory::Industrial, 1.0),
    ("uranium_ore", "铀矿", ItemCategory::Industrial, 1.0),
    ("charcoal", "木炭", ItemCategory::Industrial, 1.0),
    ("glass", "玻璃", ItemCategory::Industrial, 1.0),
    ("tempered_glass", "强化玻璃", ItemCategory::Industrial, 1.0),
    ("quartz_glass", "石英玻璃", ItemCategory::Industrial, 1.0),
    ("plastic", "塑料", ItemCategory::Industrial, 1.0),
    ("pla", "PLA", ItemCategory::Industrial, 1.0),
    ("pe", "PE", ItemCategory::Industrial, 1.0),
    ("lubricant", "润滑油", ItemCategory::Industrial, 1.0),
    ("cable", "电缆", ItemCategory::Industrial, 1.0),
    ("insulation", "绝缘材料", ItemCategory::Industrial, 1.0),
    ("spare_part", "备件", ItemCategory::Industrial, 0.5), // D11 初始款
    ("mech_part", "机械备件", ItemCategory::Industrial, 0.5),
    ("elec_part", "电子备件", ItemCategory::Industrial, 0.2),
    ("electronics_l1", "电子件 L1", ItemCategory::Industrial, 0.2),
    ("electronics_l2", "电子件 L2", ItemCategory::Industrial, 0.2),
    ("electronics_l3", "电子件 L3", ItemCategory::Industrial, 0.2),
    ("electronics_l4", "电子件 L4", ItemCategory::Industrial, 0.2),
    ("chip_basic", "简单芯片", ItemCategory::Industrial, 0.1),
    ("chip_iot", "物联网芯片", ItemCategory::Industrial, 0.1),
    ("chip_hpc", "高性能芯片", ItemCategory::Industrial, 0.1),
    ("enzyme", "酶", ItemCategory::Bio, 1.0),
    ("organic_acid", "有机酸", ItemCategory::Bio, 1.0),
    ("lactic_acid", "乳酸", ItemCategory::Bio, 1.0),
    ("acetic_acid", "醋酸", ItemCategory::Bio, 1.0),
    ("probiotic", "益生菌", ItemCategory::Bio, 1.0),
    ("drug_intermediate", "药物中间体", ItemCategory::Bio, 1.0),
    ("nutrient_solution", "营养液", ItemCategory::Bio, 1.0),
    ("sugary_liquor", "糖化液", ItemCategory::Bio, 1.0),
    ("ground_feed", "粉碎粮", ItemCategory::Bio, 1.0),
    ("fermentation_residue", "发酵渣", ItemCategory::Bio, 1.0),
    ("bcaa", "BCAA", ItemCategory::Medical, 1.0),
    ("creatine", "肌酸", ItemCategory::Chemical, 1.0),
    ("hmb", "HMB", ItemCategory::Chemical, 1.0),
    ("antibiotic", "抗生素", ItemCategory::Medical, 1.0),
    ("vitamin_c", "维生素 C", ItemCategory::Medical, 1.0),
    ("vitamin_d", "维生素 D", ItemCategory::Medical, 1.0),
    ("sleep_inducer", "休眠诱导剂", ItemCategory::Medical, 0.5),
    ("sleep_short", "短效诱导剂", ItemCategory::Medical, 0.5),
    ("sleep_long", "长效诱导剂", ItemCategory::Medical, 0.5),
    ("wake_agent", "唤醒剂", ItemCategory::Medical, 0.5),
    ("wake_fast", "快速唤醒剂", ItemCategory::Medical, 0.5),
    ("painkiller", "止痛药", ItemCategory::Medical, 1.0),
    ("rad_scrubber", "辐射清除剂", ItemCategory::Medical, 1.0),
    ("sulfuric_acid", "硫酸", ItemCategory::Chemical, 1.0),
    ("hydrochloric_acid", "盐酸", ItemCategory::Chemical, 1.0),
    ("nitric_acid", "硝酸", ItemCategory::Chemical, 1.0),
    ("sodium_hydroxide", "氢氧化钠", ItemCategory::Chemical, 1.0),
    ("chlorine", "氯气", ItemCategory::Chemical, 1.0),
    ("ammonia", "氨", ItemCategory::Chemical, 1.0),
    ("surfactant", "表面活性剂", ItemCategory::Chemical, 1.0),
    ("explosive_anfo", "硝铵炸药", ItemCategory::Chemical, 1.0),
    ("refrigerant_nh3", "氨制冷剂", ItemCategory::Chemical, 1.0),
    ("catalyst_v2o5", "V₂O₅ 催化剂", ItemCategory::Chemical, 1.0),
    ("catalyst_iron", "铁系催化剂", ItemCategory::Chemical, 1.0),
    ("catalyst_pt", "铂钯催化剂", ItemCategory::Chemical, 1.0),
    ("pyrethrin", "除虫菊酯", ItemCategory::Chemical, 1.0),
    ("organophosphate", "有机磷农药", ItemCategory::Chemical, 1.0),
    ("bt_powder", "Bt 粉剂", ItemCategory::Bio, 1.0),
    ("tool_kit", "工具包", ItemCategory::Equipment, 10.0),
    ("water_bag", "折叠水袋", ItemCategory::Equipment, 0.5),
    ("power_tool", "电动工具", ItemCategory::Equipment, 3.0),
    ("survey_kit", "勘探包", ItemCategory::Equipment, 2.0),
    ("protective_suit", "防护服", ItemCategory::Equipment, 5.0),
    ("chemical_suit", "防化服", ItemCategory::Equipment, 8.0),
    ("radiation_suit", "辐射服", ItemCategory::Equipment, 12.0),
    ("muscle_stim", "肌肉刺激仪", ItemCategory::Equipment, 2.0),
    ("battery_l1", "铅酸电池", ItemCategory::Equipment, 30.0),
    ("battery_l2", "LFP 电池", ItemCategory::Equipment, 20.0),
    ("battery_l3", "高密度电池", ItemCategory::Equipment, 15.0),
    ("tablet", "只读平板", ItemCategory::Quest, 0.5),
    ("beacon", "低功率信标", ItemCategory::Quest, 2.0),
    ("biogas", "沼气", ItemCategory::Virtual, 0.0),
    ("seed_bean", "速生豆种子", ItemCategory::Agricultural, 0.01),
    ("seed_wheat", "小麦种子", ItemCategory::Agricultural, 0.01),
    ("seed_oil", "油料种子", ItemCategory::Agricultural, 0.01),
    ("seed_fiber", "纤维种子", ItemCategory::Agricultural, 0.01),
    ("seed_herb", "药草种子", ItemCategory::Agricultural, 0.01),
    ("seed_pyrethrum", "除虫菊种子", ItemCategory::Agricultural, 0.01),
    ("seed_green", "绿肥种子", ItemCategory::Agricultural, 0.01)];

/// 从 RON 文件加载（缺失则回落内置，不 panic —— 资源填充期允许缺文件）。
pub fn load_ron_text(path: &Path) -> Option<String> {
    if path.exists() {
        std::fs::read_to_string(path).ok()
    } else {
        None
    }
}

pub fn data_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")
}

/// 占位注释生成：供 UI 展示「未填充资源」。
pub fn placeholder_notice(item: &ItemId) -> String {
    format!("{} —— 数据未填充，使用默认占位参数", item)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_items_cover_critical_ids() {
        let ids: Vec<&str> = KEY_ITEMS.iter().map(|i| i.0).collect();
        for required in ["food", "water", "metal_ore", "spare_part", "electronics_l1", "sleep_inducer", "nutrient_solution"] {
            assert!(ids.contains(&required), "missing {required}");
        }
    }
    #[test]
    fn spare_part_mass_reflects_d11() {
        let sp = KEY_ITEMS.iter().find(|i| i.0 == "spare_part").unwrap();
        assert_eq!(sp.3, 0.5);
    }
}
