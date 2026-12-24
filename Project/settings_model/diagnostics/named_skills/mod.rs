mod skill_demand;
mod skill_refs;

pub use skill_demand::{Force, SkillCall, explanation, proposal};
pub use skill_refs::{
    ProjectSkills, named_skill, skill_name, skill_text, validate_named_skill, validate_skill,
};
