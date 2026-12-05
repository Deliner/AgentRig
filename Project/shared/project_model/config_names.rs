// DECISION: D038
pub const FILE: &str = ".agentrig/project.yaml";

pub fn module(section: &str) -> String {
    format!(".agentrig/{section}.yaml")
}
