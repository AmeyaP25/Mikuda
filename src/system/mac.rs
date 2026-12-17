use super::{Abilities, System};

pub struct Mac;

impl System for Mac {
    fn name(&self) -> &'static str {
        "Mac"
    }

    fn abilities(&self) -> Abilities {
        Abilities::NONE
    }
}
