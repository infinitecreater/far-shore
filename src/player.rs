//! 玩家状态与移动/跳跃物理。
//!
//! 玩家数据与物理集中在此，方法实现在 `World` 上——碰撞查询依赖世界中的
//! 建筑占位与地形，因此选择 inherent impl 而非独立 trait。
//! 后续添加冲刺、攀爬、游泳等移动能力时，只需在本文件新增状态字段与物理方法。

use crate::collision::{self, Blocker};
use crate::types::terrain_height;
use serde::{Deserialize, Serialize};

/// 重力加速度（米/秒²）。
pub const GRAVITY: f32 = 16.0;
/// 起跳速度（米/秒），最高约 1.3 m，刚好越过 1 m 台阶。
pub const JUMP_SPEED: f32 = 6.5;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayerVitals {
    pub hunger: f32,
    pub thirst: f32,
    pub fatigue: f32,
    pub health: f32,
    pub temperature: f32,
    pub oxygen: f32,
    pub radiation: f32,
}

impl Default for PlayerVitals {
    fn default() -> Self {
        Self {
            hunger: 100.0,
            thirst: 100.0,
            fatigue: 100.0,
            health: 100.0,
            temperature: 36.5,
            oxygen: 100.0,
            radiation: 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub x: f32,
    pub z: f32,
    /// 玩家所在楼层（用于建筑交互与占位查询）。
    pub y: i16,
    /// 脚底连续高度（米），由地形、跳跃与重力共同决定。
    #[serde(default)]
    pub height: f32,
    /// 垂直速度（米/秒），跳跃时为正，重力持续下拉。
    #[serde(skip)]
    pub vertical_velocity: f32,
    /// 是否站在地面或建筑顶面上（决定能否再次起跳）。
    #[serde(skip)]
    pub grounded: bool,
    /// 最近一次移动被何种碰撞阻挡（用于 HUD 提示，不参与存档）。
    #[serde(skip)]
    pub last_blocker: Option<Blocker>,
    pub vitals: PlayerVitals,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            x: 0.0,
            z: 0.0,
            y: 0,
            height: 0.0,
            vertical_velocity: 0.0,
            grounded: true,
            last_blocker: None,
            vitals: PlayerVitals::default(),
        }
    }
}

impl crate::world::World {
    /// 扩展点：楼层占位查询，供寻路/AI 使用。
    #[allow(dead_code)]
    pub fn can_walk(&self, x: i32, z: i32, y: i16) -> bool {
        !self.occupancy.contains_key(&(x, y, z))
    }

    /// 指定位置的地面高度（米）。格子中心为整数坐标，故用 round 而非 floor。
    pub fn ground_height(&self, x: f32, z: f32) -> f32 {
        terrain_height(self.seed, x.round() as i32, z.round() as i32) as f32
    }

    /// 玩家脚下的支撑高度：地面与建筑顶面取较高者（可站在屋顶）。
    fn support_height(&self) -> f32 {
        let ground = self.ground_height(self.player.x, self.player.z);
        let roof = collision::support_height(self, self.player.x, self.player.z, self.player.height);
        ground.max(roof)
    }

    /// 每帧推进垂直物理：着地时贴合地形/屋顶，离地后受重力下落。
    /// 走坡与跨台阶平滑跟随；走下陡坎则转入自由落体；落地重新允许起跳。
    pub fn update_height(&mut self, dt: f32) {
        let support = self.support_height();
        if self.player.grounded {
            let diff = support - self.player.height;
            if diff < -0.6 {
                // 脚下支撑突然降低（走下边缘/屋顶），开始下落。
                self.player.grounded = false;
                self.player.vertical_velocity = 0.0;
            } else {
                // 着地：平滑贴合地形，上台阶不瞬移。
                let step = dt * 6.0;
                self.player.height += if diff.abs() <= step { diff } else { diff.signum() * step };
                self.player.vertical_velocity = 0.0;
                return;
            }
        }

        self.player.vertical_velocity -= GRAVITY * dt;
        let mut next = self.player.height + self.player.vertical_velocity * dt;
        // 上升时头顶撞到建筑：立即停止上升，不穿模。
        if self.player.vertical_velocity > 0.0
            && collision::can_stand(self, self.player.x, self.player.z, next, collision::PLAYER_BODY_H).is_err()
        {
            self.player.vertical_velocity = 0.0;
            next = self.player.height;
            self.player.last_blocker = Some(Blocker::Building);
        }
        if next <= support {
            self.player.height = support;
            self.player.vertical_velocity = 0.0;
            self.player.grounded = true;
        } else {
            self.player.height = next;
        }
    }

    /// 空格起跳：仅在着地时生效，返回是否真的跳起。
    pub fn jump(&mut self) -> bool {
        if !self.player.grounded {
            return false;
        }
        self.player.vertical_velocity = JUMP_SPEED;
        self.player.grounded = false;
        self.player.last_blocker = None;
        true
    }

    pub fn move_player(&mut self, dx: f32, dz: f32, dt: f32) {
        let v = &self.player.vitals;
        let mut speed = 4.0;
        if v.fatigue < 20.0 || v.health < 50.0 {
            speed *= 0.7;
        }
        if v.health < 25.0 {
            speed *= 0.6;
        }
        let len = (dx * dx + dz * dz).sqrt();
        if len < 1e-5 {
            return;
        }
        let step = speed * dt / len;
        let nx = self.player.x + dx * step;
        let nz = self.player.z + dz * step;
        let feet = self.player.height;
        let body = collision::PLAYER_BODY_H;
        // 逐轴判定：撞到一侧时仍能沿另一侧滑动，避免贴墙卡死。
        let mut blocked = None;
        match collision::can_stand(self, nx, self.player.z, feet, body) {
            Ok(()) => self.player.x = nx,
            Err(b) => blocked = Some(b),
        }
        match collision::can_stand(self, self.player.x, nz, feet, body) {
            Ok(()) => self.player.z = nz,
            Err(b) => blocked = blocked.or(Some(b)),
        }
        // 只有两轴都通过才清除记录；零位移轴不得冲掉另一轴的阻挡。
        self.player.last_blocker = blocked;
    }
}
