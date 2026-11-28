//! FAR SHORE 引擎 —— 《远岸》设计文档 v5.2 的确定性模拟核心。
//! 目标：PC / Rust / 2.5D 等距；本 crate 为无渲染依赖的 headless 引擎，
//! 供模拟器、测试与上层 UI（macroquad）调用。
//!
//! 设计原则（§22）：
//!  - 单一写入口：所有状态变更走 World::execute(Command)
//!  - 确定性：随机性只来自 hash(seed, day, id, seq)
//!  - 守恒：每条命令返回 Effect 账本，纯转移强制守恒断言
//!  - 固定顺序：每日 06:00 按 §22.3 结算
//!  - 数据驱动：data/*.ron 为未来资源填充位

pub mod types;
pub mod rng;
pub mod data;
pub mod inventory;
pub mod industry;
pub mod farm;
pub mod ranch;
pub mod bio;
pub mod metallurgy;
pub mod chemical;
pub mod electronics;
pub mod energy;
pub mod world;
pub mod sim;
pub mod win32;
pub mod audio;
pub mod iso;
pub mod sandbox;
pub mod client;
