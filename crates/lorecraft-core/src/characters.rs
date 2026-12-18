use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const ICON_SIZE: usize = 16;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct StateVar {
    pub key: String,
    pub value: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Character {
    pub id: u64,
    pub name: String,
    pub role: String,
    #[serde(default)]
    pub age: String,
    pub color: [u8; 3],
    pub vars: Vec<StateVar>,
    pub icon: Option<Vec<u32>>,
    #[serde(default)]
    pub icon_hidden: bool,
}

pub fn flood_fill_icon(pixels: &mut [u32], x: usize, y: usize, new_color: u32) {
    if x >= ICON_SIZE || y >= ICON_SIZE || pixels.len() != ICON_SIZE * ICON_SIZE {
        return;
    }
    let start = y * ICON_SIZE + x;
    let target = pixels[start];
    if target == new_color {
        return;
    }
    let mut pending = vec![start];
    while let Some(index) = pending.pop() {
        if pixels.get(index).copied() != Some(target) {
            continue;
        }
        pixels[index] = new_color;
        let px = index % ICON_SIZE;
        let py = index / ICON_SIZE;
        if px > 0 {
            pending.push(index - 1);
        }
        if px + 1 < ICON_SIZE {
            pending.push(index + 1);
        }
        if py > 0 {
            pending.push(index - ICON_SIZE);
        }
        if py + 1 < ICON_SIZE {
            pending.push(index + ICON_SIZE);
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum StateOp {
    #[default]
    Set,
    Add,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct StateChange {
    pub character_id: u64,
    pub key: String,
    pub op: StateOp,
    pub value: String,
}

pub fn apply_state_changes(runtime: &mut HashMap<u64, Vec<StateVar>>, changes: &[StateChange]) {
    for change in changes {
        let vars = runtime.entry(change.character_id).or_default();
        let index = vars.iter().position(|var| var.key == change.key);
        match (change.op, index) {
            (StateOp::Set, Some(index)) => vars[index].value = change.value.clone(),
            (StateOp::Set, None) => vars.push(StateVar { key: change.key.clone(), value: change.value.clone() }),
            (StateOp::Add, Some(index)) => {
                let current = vars[index].value.parse::<f64>();
                let added = change.value.parse::<f64>();
                vars[index].value = match (current, added) {
                    (Ok(current), Ok(added)) => (current + added).to_string(),
                    _ => format!("{}{}", vars[index].value, change.value),
                };
            }
            (StateOp::Add, None) => vars.push(StateVar { key: change.key.clone(), value: change.value.clone() }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn state_changes_set_add_and_create_keys() {
        let mut vars = HashMap::from([(1, vec![StateVar { key: "trust".into(), value: "2".into() }])]);
        apply_state_changes(
            &mut vars,
            &[
                StateChange { character_id: 1, key: "trust".into(), op: StateOp::Add, value: "10".into() },
                StateChange { character_id: 1, key: "mood".into(), op: StateOp::Set, value: "calm".into() },
                StateChange { character_id: 1, key: "trust".into(), op: StateOp::Set, value: "5".into() },
            ],
        );
        assert_eq!(vars[&1].iter().find(|var| var.key == "trust").map(|var| var.value.as_str()), Some("5"));
        assert_eq!(vars[&1].iter().find(|var| var.key == "mood").map(|var| var.value.as_str()), Some("calm"));
    }

    #[test]
    fn flood_fill_changes_only_connected_pixels_and_handles_invalid_input() {
        let mut pixels = vec![0; ICON_SIZE * ICON_SIZE];
        for y in 0..ICON_SIZE {
            pixels[y * ICON_SIZE + 8] = 1;
        }
        flood_fill_icon(&mut pixels, 0, 0, 2);
        assert_eq!(pixels[0], 2);
        assert_eq!(pixels[ICON_SIZE - 1], 0);
        assert_eq!(pixels[8], 1);
        assert_eq!(pixels[ICON_SIZE], 2);
        flood_fill_icon(&mut pixels, ICON_SIZE, 0, 3);
        flood_fill_icon(&mut pixels, 0, 0, 2);
        assert_eq!(pixels[0], 2);
    }
}
