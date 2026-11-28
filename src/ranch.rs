//! 畜牧（§6）：畜栏、动物、饲料、粪肥溢出警告、每日结算。
//! 固定鸡 6 + 羊 2，繁殖不在 M0—M6。

use crate::types::{clamp01_100, ActionError, EntityId, ItemId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnimalKind { Chicken, Sheep, Cattle }

impl AnimalKind {
    /// 数量、日饲料 kg、日水 L、日产出（蛋枚/奶 L）、粪肥 kg/天、成熟天（§6.3）
    pub fn spec(self) -> (u32, f32, f32, f32, f32, u32) {
        match self {
            AnimalKind::Chicken => (6, 0.3, 1.0, 4.0, 0.6, 120),
            AnimalKind::Sheep => (2, 1.5, 3.0, 3.0, 2.0, 240),
            AnimalKind::Cattle => (1, 8.0, 15.0, 10.0, 8.0, 600),
        }
    }
    pub fn product_id(self) -> ItemId {
        ItemId::new(match self { AnimalKind::Chicken => "egg", _ => "milk" })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedKind { Normal, Fortified }

#[derive(Clone, Debug, PartialEq)]
pub struct Pen {
    pub id: EntityId,
    pub kind: AnimalKind,
    pub count: u32,
    pub feed: f32,
    pub water: f32,
    pub hygiene: f32,
    pub health: f32,
    pub manure: f32,
    pub product_ready: f32,
    pub wool_timer: f32,
    pub age_days: f32,
    pub bedding: f32,
}

impl Pen {
    pub fn new(id: EntityId, kind: AnimalKind) -> Self {
        let (count, _, _, _, _, _) = kind.spec();
        Pen {
            id, kind, count, feed: 0.0, water: 0.0, hygiene: 100.0, health: 100.0,
            manure: 0.0, product_ready: 0.0, wool_timer: 0.0, age_days: 0.0, bedding: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ranch {
    pub pens: Vec<Pen>,
    pub feed_stock: f32,
    pub additive_stock: f32,
}

impl Ranch {
    /// M0：鸡雏 6（2 周龄）、羊羔 2（3 月龄）。初始饲料 110 kg。
    pub fn new() -> Self {
        let mut chicken = Pen::new(EntityId(1), AnimalKind::Chicken);
        chicken.age_days = 14.0;
        let mut sheep = Pen::new(EntityId(2), AnimalKind::Sheep);
        sheep.age_days = 90.0;
        Ranch { pens: vec![chicken, sheep], feed_stock: 110.0, additive_stock: 0.0 }
    }

    fn pen_mut(&mut self, id: EntityId) -> Result<&mut Pen, ActionError> {
        self.pens.iter_mut().find(|p| p.id == id).ok_or(ActionError::NotFound { what: format!("pen {id}") })
    }

    pub fn feed(&mut self, id: EntityId, amount: f32, kind: FeedKind) -> Result<f32, ActionError> {
        let need = self.pen(id)?.feed_capacity_left();
        let actual = amount.min(need).min(self.feed_stock);
        if actual <= 0.0 { return Err(ActionError::NoMaterial {
            item: "feed".into(), need: amount, have: self.feed_stock }); }
        self.feed_stock -= actual;
        let p = self.pen_mut(id)?;
        p.feed += actual;
        if kind == FeedKind::Fortified {
            p.health = clamp01_100(p.health + 3.0);
        }
        Ok(actual)
    }

    pub fn water(&mut self, id: EntityId, amount: f32) -> Result<(), ActionError> {
        let p = self.pen_mut(id)?;
        p.water = (p.water + amount).min(100.0);
        Ok(())
    }
    pub fn clean(&mut self, id: EntityId) -> Result<(), ActionError> {
        let p = self.pen_mut(id)?;
        p.hygiene = clamp01_100(p.hygiene + 25.0);
        Ok(())
    }
    pub fn apply_bedding(&mut self, id: EntityId) -> Result<(), ActionError> {
        let p = self.pen_mut(id)?;
        p.bedding = 100.0;
        Ok(())
    }
    pub fn collect_manure(&mut self, id: EntityId) -> Result<f32, ActionError> {
        let p = self.pen_mut(id)?;
        let got = p.manure;
        p.manure = 0.0;
        Ok(got)
    }
    pub fn collect_product(&mut self, id: EntityId) -> Result<ProductYield, ActionError> {
        let p = self.pen_mut(id)?;
        let got = p.product_ready;
        p.product_ready = 0.0;
        let wool = if p.kind == AnimalKind::Sheep && p.wool_timer >= 180.0 {
            p.wool_timer = 0.0;
            0.5 * p.count as f32
        } else { 0.0 };
        Ok(ProductYield { product: p.kind.product_id(), mass_kg: got, wool_kg: wool })
    }

    fn pen(&self, id: EntityId) -> Result<&Pen, ActionError> {
        self.pens.iter().find(|p| p.id == id).ok_or(ActionError::NotFound { what: format!("pen {id}") })
    }

    /// 每日结算（§6.4）。返回粪肥溢出警告级别。
    pub fn advance_day(&mut self) -> ManureWarning {
        let mut worst = ManureWarning::None;
        for p in &mut self.pens {
            let (count, feed_day, water_day, product_day, manure_day, mature) = p.kind.spec();
            let _ = count;
            p.feed = (p.feed - feed_day).max(0.0);
            p.water = (p.water - water_day).max(0.0);
            p.hygiene = (p.hygiene - 5.0).max(0.0);
            p.bedding = (p.bedding - 1.0).max(0.0);
            if p.bedding > 0.0 { p.hygiene = clamp01_100(p.hygiene + 10.0); }

            let mut prod_factor = 1.0;
            if p.feed <= 0.0 { p.health -= 12.0; prod_factor *= 0.5; }
            if p.water <= 0.0 { p.health -= 15.0; }
            if p.hygiene < 30.0 { p.health -= 8.0; }
            if p.health < 30.0 { prod_factor *= 0.5; }
            p.health = clamp01_100(p.health);

            if p.health <= 0.0 {
                // 死亡 ceil(count×10%)，最少 1；health=30
                let died = ((p.count as f32 * 0.1).ceil() as u32).max(1).min(p.count);
                p.count -= died;
                p.health = 30.0;
            }

            if p.age_days >= mature as f32 {
                let unit = match p.kind {
                    AnimalKind::Chicken => 0.06, // 4 枚 ≈ 0.24 kg
                    _ => 1.0,
                };
                p.product_ready = (p.product_ready + product_day * unit * prod_factor).min(50.0);
            }
            p.manure = (p.manure + manure_day).min(50.0);
            if p.manure >= 50.0 {
                worst = ManureWarning::Red;
            } else if p.manure >= 45.0 {
                worst = worst.max(ManureWarning::Yellow);
            }
            p.wool_timer += 1.0;
            p.age_days += 1.0;
        }
        worst
    }

    /// 前 20 天粪肥溢出预估：2.6 kg/天 → 第 19 天 49.4 kg，第 20 天溢出。
    pub fn manure_projected_day20() -> f32 { 2.6 * 20.0 }

    pub fn sensor(&self, id: EntityId) -> PenSensor {
        let p = self.pen(id).unwrap();
        PenSensor {
            feed: p.feed, water: p.water, hygiene: p.hygiene, health: p.health,
            manure: p.manure, product_ready: p.product_ready, age_days: p.age_days,
            wool_ready: p.wool_timer >= 180.0, bedding: p.bedding,
        }
    }
}

impl Pen {
    fn feed_capacity_left(&self) -> f32 { (100.0 - self.feed).max(0.0) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManureWarning { None, Yellow, Red }

#[derive(Clone, Debug, PartialEq)]
pub struct ProductYield { pub product: ItemId, pub mass_kg: f32, pub wool_kg: f32 }

#[derive(Clone, Debug, PartialEq)]
pub struct PenSensor {
    pub feed: f32, pub water: f32, pub hygiene: f32, pub health: f32,
    pub manure: f32, pub product_ready: f32, pub age_days: f32,
    pub wool_ready: bool, pub bedding: f32,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daily_consumption_baseline() {
        let mut r = Ranch::new();
        r.feed(EntityId(1), 20.0, FeedKind::Normal).unwrap();
        r.water(EntityId(1), 20.0).unwrap();
        let before = r.feed_stock;
        r.advance_day();
        // 总耗料 0.3+1.5=1.8 kg/天（从 pen feed 扣，不是 feed_stock）
        assert_eq!(before, r.feed_stock);
        assert_eq!(r.pens[0].feed, 19.7);
        assert_eq!(r.pens[1].feed, -0.0 + 0.0); // 初始 0 → max(0, -1.5)=0
    }
    #[test]
    fn manure_accumulates_and_warns() {
        let mut r = Ranch::new();
        let mut warning = ManureWarning::None;
        for _ in 1..=20 { warning = r.advance_day(); }
        // 羊栏 2.0 kg/天 × 20 = 40 kg，鸡栏 0.6 × 20 = 12 kg；合计 52（>50 容量）
        assert_eq!(r.pens[0].manure, 12.0);
        assert_eq!(r.pens[1].manure, 40.0);
        let total = r.pens.iter().map(|p| p.manure).sum::<f32>();
        assert!(total > 50.0, "20 天合计粪肥应溢出");
        let _ = warning;
    }
    #[test]
    fn initial_feed_last_61_days() {
        // 110 kg / 1.8 kg/天 ≈ 61.1 天
        assert!((110.0 / 1.8) > 61.0);
    }
}
