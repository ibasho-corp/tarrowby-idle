//! Keeps a coding agent from opening the game's window on the screen of the
//! person who works there (ticket 0753). `main` asks before anything else.

/// What a coding agent's shell sets: Claude Code, Codex (two), Cursor,
/// Gemini, and the name some of them share.
// check-text: not player text, environment variables
const AGENT_VARS: [&str; 6] = [
    "CLAUDECODE",
    "CODEX_THREAD_ID",
    "CODEX_CI",
    "CURSOR_AGENT",
    "GEMINI_CLI",
    "AI_AGENT",
];

/// Set to `1`, it lets an agent open the window: for a person who asked.
// check-text: not player text, an environment variable
const ALLOW_VAR: &str = "GAME_WINDOW";

/// The engine's start check opens no window (`shuyi-app`).
// check-text: not player text, an environment variable
const START_CHECK_VAR: &str = "SHUYI_START_CHECK";

/// Why this program must not open its window, if it mustn't. `debug` is
/// whether this is a debug build: a release build always opens. `var` reads
/// the environment.
pub fn refusal(debug: bool, var: impl Fn(&str) -> Option<String>) -> Option<String> {
    let set = |name: &str| var(name).is_some_and(|value| !value.is_empty());
    if !debug || var(ALLOW_VAR).as_deref() == Some("1") || set(START_CHECK_VAR) {
        return None;
    }
    let agent = AGENT_VARS.into_iter().find(|name| set(name))?;
    // check-text: not player text, a line for the agent in its terminal
    Some(format!(
        "error: a coding agent started this ({agent} is set), and it would open the game's window \
         on someone's screen: use tests, `cargo shuyi verify` or `cargo shuyi frame-png`, \
         or set {ALLOW_VAR}=1 if the person here asked for the window"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(debug: bool, vars: &[(&str, &str)]) -> Option<String> {
        refusal(debug, |name| {
            let (_, value) = vars.iter().find(|(var, _)| *var == name)?;
            Some((*value).to_owned())
        })
    }

    #[test]
    fn an_agent_opens_no_window_in_a_debug_build() {
        for agent in AGENT_VARS {
            let why = refused(true, &[(agent, "1")]).expect(agent);
            assert!(why.contains(agent) && why.contains("frame-png"), "{why}");
            assert_eq!(why.lines().count(), 1);
        }
    }

    #[test]
    fn a_person_a_release_build_and_a_start_check_are_let_through() {
        assert_eq!(refused(true, &[]), None);
        assert_eq!(refused(true, &[("CLAUDECODE", "")]), None);
        assert_eq!(refused(false, &[("CLAUDECODE", "1")]), None);
        let check = [("CLAUDECODE", "1"), (START_CHECK_VAR, "report.json")];
        assert_eq!(refused(true, &check), None);
    }

    #[test]
    fn only_a_one_allows_the_window() {
        assert_eq!(
            refused(true, &[("CLAUDECODE", "1"), (ALLOW_VAR, "1")]),
            None
        );
        assert!(refused(true, &[("CLAUDECODE", "1"), (ALLOW_VAR, "0")]).is_some());
    }
}
