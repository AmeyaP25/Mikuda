use super::{Abilities, System};

pub struct Windows;

impl System for Windows {
    fn name(&self) -> &'static str {
        "Windows"
    }

    fn abilities(&self) -> Abilities {
        Abilities::NONE
    }
}
