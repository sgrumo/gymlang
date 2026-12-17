//! The sessions of several files in the order in which they happened.

use crate::model::file::{File, Session};

/// Sorts sessions by date and time, each with the position of its file. One with
/// no date takes those of the session above it in its file.
pub(crate) fn in_time_order(files: &[File]) -> Vec<(usize, &Session)> {
    let mut sessions = Vec::new();
    for (position, file) in files.iter().enumerate() {
        // `None` sorts before every date and every time.
        let mut moment = (None, None);
        for session in file.blocks.iter().flat_map(|block| &block.sessions) {
            if session.date.is_some() {
                moment = (session.date, session.time);
            }
            sessions.push((moment, (position, session)));
        }
    }
    // This sort is stable: equal moments stay in file order.
    sessions.sort_by_key(|(moment, _)| *moment);
    sessions.into_iter().map(|(_, session)| session).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::file::Name;
    use crate::parser::parse;

    #[test]
    fn undated_sessions_stay_below_the_one_above() {
        let files = [
            parse("# 2026-12-03 C\n# D\n# 2026-12-01 18:00 B"),
            parse("# First\n# 2026-12-01 A"),
        ];

        let names: Vec<_> = in_time_order(&files)
            .iter()
            .filter_map(|(_, session)| session.name())
            .map(Name::as_str)
            .collect();

        assert_eq!(names, ["First", "A", "B", "C", "D"]);
    }
}
