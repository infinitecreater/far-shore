//! 存档文件读写。
//!
//! 路径与错误处理集中在此。后续改成多槽位或云存档时，只需替换本文件的三个函数，
//! 调用方（输入分发）无需改动。

use crate::world::World;
use std::path::PathBuf;

/// 当前唯一存档槽位。
pub const SAVE_PATH: &str = "far_shore_save.ron";

pub fn save(world: &World) -> Result<PathBuf, String> {
    let path = PathBuf::from(SAVE_PATH);
    let text = world.to_ron()?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn load() -> Result<World, String> {
    let text = std::fs::read_to_string(SAVE_PATH).map_err(|e| e.to_string())?;
    World::from_ron(&text)
}
