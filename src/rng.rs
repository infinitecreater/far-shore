//! 确定性随机与天气（§22.2 / §2.2 / §26.4）
//! 关键契约：天气 hash(day, region)；染菌 hash(day, reactor_id, batch_id)；
//! 脚本 rand() hash(day, robot_id, action_seq)。快进只压缩现实时钟，不压缩 tick 序列。

use crate::types::RegionId;

/// SplitMix64 —— 纯函数式确定性伪随机。
#[derive(Clone, Debug)]
pub struct SimRng {
    pub seed: u64,
    pub counter: u64,
}

impl SimRng {
    pub fn new(seed: u64) -> Self {
        SimRng { seed, counter: 0 }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.counter += 1;
        mix64(self.seed.wrapping_add(self.counter))
    }

    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 11) as f32 / (1u64 << 53) as f32
    }

    /// 按给定域/键派生一个独立 RNG（用于 reactor/robot 等分域）。
    pub fn derive(seed: u64, domain: &str, key: u64) -> SimRng {
        let mut s = seed;
        for b in domain.bytes() {
            s = mix64(s ^ b as u64);
        }
        SimRng::new(mix64(s ^ key))
    }
}

#[inline]
pub fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// hash(day, region) —— 天气与区域污染的确定性来源。
pub fn hash_day_region(seed: u64, day: u32, region: RegionId) -> u64 {
    mix64(seed ^ ((day as u64) << 32) ^ (region.0 as u64).wrapping_mul(0x9E37_79B9))
}

/// hash(day, robot_id, action_seq) —— 脚本 rand()。
pub fn hash_day_robot_action(seed: u64, day: u32, robot_id: u32, action_seq: u64) -> u64 {
    mix64(seed ^ (day as u64) << 40 ^ (robot_id as u64) << 20 ^ action_seq)
}

/// hash(day, reactor_id, batch_id) —— 染菌。
pub fn hash_contamination(seed: u64, day: u32, reactor_id: u32, batch_id: u32) -> u64 {
    mix64(seed ^ (day as u64) << 42 ^ (reactor_id as u64) << 21 ^ batch_id as u64)
}

/// 天气（§2.2）：晴 50%(1.0)、多云 25%(0.5)、雨 20%(0.2)、风暴 5%(0)。
/// 期望系数 0.665；阴雨条件均值 0.33（D4，禁止改成 0.2/0.25）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    Clear,
    Cloudy,
    Rain,
    Storm,
}

impl Weather {
    pub const EXPECTED_SOLAR_FACTOR: f32 = 0.665;
    /// 非晴天日的条件均值：0.25*0.5 + 0.20*0.2 + 0.05*0 / 0.50 = 0.33
    pub const OVERCAST_CONDITIONAL_MEAN: f32 = 0.33;

    pub fn solar_factor(self) -> f32 {
        match self {
            Weather::Clear => 1.0,
            Weather::Cloudy => 0.5,
            Weather::Rain => 0.2,
            Weather::Storm => 0.0,
        }
    }
    pub fn is_rainy(self) -> bool {
        matches!(self, Weather::Rain | Weather::Storm)
    }
    pub fn code(self) -> u8 {
        match self {
            Weather::Clear => 0,
            Weather::Cloudy => 1,
            Weather::Rain => 2,
            Weather::Storm => 3,
        }
    }
    /// 按 hash 值取天气。区间固定，保证可复现。
    pub fn from_hash(h: u64) -> Weather {
        let r = (h >> 32) as f32 / u32::MAX as f32;
        if r < 0.50 {
            Weather::Clear
        } else if r < 0.75 {
            Weather::Cloudy
        } else if r < 0.95 {
            Weather::Rain
        } else {
            Weather::Storm
        }
    }
}

/// 日均温度（§5.3）：非冬非雨 11°C；雨 8°C；风暴 6.5°C；冬季 1°C。
/// 简化：day%120 >= 90 视为冬季（实现占位，可由 data/climate.ron 覆盖）。
pub fn daily_temperature(weather: Weather, day: u32) -> f32 {
    let winter = (day % 120) >= 90;
    if winter {
        1.0
    } else {
        match weather {
            Weather::Clear | Weather::Cloudy => 11.0,
            Weather::Rain => 8.0,
            Weather::Storm => 6.5,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_weather() {
        let a = Weather::from_hash(hash_day_region(42, 10, RegionId(0)));
        let b = Weather::from_hash(hash_day_region(42, 10, RegionId(0)));
        assert_eq!(a, b);
    }
    #[test]
    fn weather_distribution_roughly_matches() {
        let mut counts = [0u32; 4];
        for day in 0..20000 {
            let w = Weather::from_hash(hash_day_region(7, day, RegionId(0)));
            counts[w.code() as usize] += 1;
        }
        let total: u32 = counts.iter().sum();
        let clear = counts[0] as f32 / total as f32;
        assert!((clear - 0.5).abs() < 0.02, "clear={clear}");
        let storm = counts[3] as f32 / total as f32;
        assert!((storm - 0.05).abs() < 0.02, "storm={storm}");
    }
    #[test]
    fn expected_solar_factor() {
        let e = 0.5 * 1.0 + 0.25 * 0.5 + 0.2 * 0.2 + 0.05 * 0.0;
        assert!((e - Weather::EXPECTED_SOLAR_FACTOR).abs() < 1e-6);
        let overcast = (0.25 * 0.5 + 0.2 * 0.2 + 0.05 * 0.0) / 0.5;
        assert!((overcast - Weather::OVERCAST_CONDITIONAL_MEAN).abs() < 1e-6);
    }
}
