use super::{Abilities, System};

pub struct Linux;

impl System for Linux {
    fn name(&self) -> &'static str {
        "Linux"
    }

    fn abilities(&self) -> Abilities {
        Abilities::NONE
    }
}
