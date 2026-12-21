//! The lanes view (Raias): which column each task card is in, and how cards move.
//! Pure functions over the app state; the app calls them when something really happens
//! (a status change, a drag, an edit of the columns). Nothing here polls.

use crate::model::{AppState, Board, Column, ColumnRule, PrInfo, PrState, DEFAULT_COLUMN_IDS};
use anyhow::{anyhow, Result};

const MAX_COLUMNS: usize = 12;

fn rule_for_status(status: &str) -> Option<ColumnRule> {
    match status {
        "working" => Some(ColumnRule::Working),
        "waiting" => Some(ColumnRule::Waiting),
        "done" => Some(ColumnRule::Done),
        _ => None,
    }
}

/// Where a card goes when it has no (valid) column yet.
fn home_column(board: &Board, draft: bool, started: bool) -> Option<String> {
    let rule = if draft {
        ColumnRule::Note
    } else if started {
        ColumnRule::Done
    } else {
        ColumnRule::Working
    };
    board.with_rule(rule).or_else(|| board.columns.first()).map(|c| c.id.clone())
}

/// The column a task that just started goes to: the one for "working", else the first one.
pub fn start_column(board: &Board) -> String {
    board.with_rule(ColumnRule::Working).or_else(|| board.columns.first()).map(|c| c.id.clone()).unwrap_or_default()
}

/// The column a new idea goes to: the backlog, else the first one.
pub fn note_column(board: &Board) -> String {
    board.with_rule(ColumnRule::Note).or_else(|| board.columns.first()).map(|c| c.id.clone()).unwrap_or_default()
}

/// Gives every project a board and every task a column. Run once after loading the state.
/// Returns whether anything changed (then the state should be saved once).
pub fn migrate(state: &mut AppState) -> bool {
    let mut changed = false;
    for p in &mut state.projects {
        if p.board.columns.is_empty() {
            p.board = Board::default();
            changed = true;
        }
    }
    let AppState { projects, tasks, .. } = state;
    for t in tasks.iter_mut() {
        let Some(p) = projects.iter().find(|p| p.id == t.project_id) else { continue };
        // Tasks of a plain folder made before "right in the project" was recorded: they work
        // in the project folder itself, and say so now.
        if !t.in_project && t.draft.is_none() && t.repos.is_empty() && t.worktree == p.location.path() {
            t.in_project = true;
            changed = true;
        }
        if !t.column.is_empty() && p.board.columns.iter().any(|c| c.id == t.column) {
            continue;
        }
        if let Some(col) = home_column(&p.board, t.draft.is_some(), t.started) {
            t.column = col;
            t.column_since = t.created_at;
            t.pinned = false;
            changed = true;
        }
    }
    changed
}

/// A task's agent reported a new status: moves its card to the column with the matching
/// rule. "idle" (terminal closed) moves nothing. A card the user placed by hand stays put on
/// "done"; a new "working" or "waiting" clears that and moves it.
///
/// Returns true when the card changed (column, or its hand-placed mark).
pub fn apply_status(state: &mut AppState, task_id: &str, status: &str, now: u64) -> bool {
    let Some(rule) = rule_for_status(status) else { return false };
    let AppState { projects, tasks, .. } = state;
    let Some(t) = tasks.iter_mut().find(|t| t.id == task_id) else { return false };
    if t.draft.is_some() {
        return false;
    }
    let Some(p) = projects.iter().find(|p| p.id == t.project_id) else { return false };
    let Some(target) = p.board.with_rule(rule) else { return false };
    if t.pinned {
        if rule == ColumnRule::Done {
            return false;
        }
        t.pinned = false;
        if t.column == target.id {
            return true;
        }
    } else if t.column == target.id {
        return false;
    }
    t.column = target.id.clone();
    t.column_since = now;
    true
}

/// The user dragged a card to a column.
pub fn move_task(state: &mut AppState, task_id: &str, column_id: &str, now: u64) -> Result<()> {
    let AppState { projects, tasks, .. } = state;
    let t = tasks.iter_mut().find(|t| t.id == task_id).ok_or_else(|| anyhow!("tarefa não encontrada"))?;
    let p = projects.iter().find(|p| p.id == t.project_id).ok_or_else(|| anyhow!("projeto não encontrado"))?;
    let col = p.board.columns.iter().find(|c| c.id == column_id).ok_or_else(|| anyhow!("coluna não encontrada"))?;
    if t.draft.is_some() && matches!(col.rule, Some(ColumnRule::Working | ColumnRule::Waiting | ColumnRule::Done)) {
        return Err(anyhow!("tarefa ainda não começou"));
    }
    if t.column != col.id {
        t.column = col.id.clone();
        t.column_since = now;
    }
    t.pinned = true;
    Ok(())
}

fn valid_color(c: &str) -> bool {
    let Some(hex) = c.strip_prefix('#') else { return false };
    matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|ch| ch.is_ascii_hexdigit())
}

/// Replaces a project's columns (names, colors, order, rules; new and removed columns).
/// Cards in a removed column go to the nearest column before it that is kept (else the first).
pub fn set_columns(state: &mut AppState, project_id: &str, columns: Vec<Column>, now: u64) -> Result<()> {
    if columns.is_empty() || columns.len() > MAX_COLUMNS {
        return Err(anyhow!("o quadro precisa ter de 1 a {MAX_COLUMNS} colunas"));
    }
    let mut cols = Vec::with_capacity(columns.len());
    for mut c in columns {
        c.id = c.id.trim().to_string();
        c.name = c.name.trim().to_string();
        c.color = c.color.trim().to_string();
        if c.id.is_empty() {
            c.id = uuid::Uuid::new_v4().to_string();
        }
        if c.name.is_empty() && !DEFAULT_COLUMN_IDS.contains(&c.id.as_str()) {
            return Err(anyhow!("toda coluna precisa de um nome"));
        }
        if c.name.chars().count() > 40 {
            return Err(anyhow!("nome de coluna longo demais"));
        }
        if !valid_color(&c.color) {
            return Err(anyhow!("cor inválida: {}", c.color));
        }
        if cols.iter().any(|o: &Column| o.id == c.id) {
            return Err(anyhow!("coluna repetida"));
        }
        if c.rule.is_some() && cols.iter().any(|o: &Column| o.rule == c.rule) {
            return Err(anyhow!("cada regra automática só pode estar em uma coluna"));
        }
        cols.push(c);
    }
    // Jotted-down tasks need somewhere to wait: a column agents do not move cards through.
    if !cols.iter().any(|c| matches!(c.rule, None | Some(ColumnRule::Note))) {
        return Err(anyhow!("deixe pelo menos uma coluna sem regra automática, ou a de tarefas anotadas"));
    }

    let AppState { projects, tasks, .. } = state;
    let p = projects.iter_mut().find(|p| p.id == project_id).ok_or_else(|| anyhow!("projeto não encontrado"))?;
    let old: Vec<String> = p.board.columns.iter().map(|c| c.id.clone()).collect();
    let new_board = Board { columns: cols };
    let keeps = |id: &str| new_board.columns.iter().any(|c| c.id == id);
    // An idea that has not started never lands in a column that means the agent is running.
    let idea_ok = |id: &str| {
        new_board.columns.iter().any(|c| c.id == id && !matches!(c.rule, Some(ColumnRule::Working | ColumnRule::Waiting | ColumnRule::Done)))
    };
    for t in tasks.iter_mut().filter(|t| t.project_id == project_id) {
        let draft = t.draft.is_some();
        if keeps(&t.column) && (!draft || idea_ok(&t.column)) {
            continue;
        }
        let pos = old.iter().position(|id| *id == t.column).unwrap_or(0);
        let before = old[..pos].iter().rev().find(|id| keeps(id) && (!draft || idea_ok(id))).cloned();
        let target = before.unwrap_or_else(|| {
            if draft {
                new_board
                    .with_rule(ColumnRule::Note)
                    .map(|c| c.id.clone())
                    .or_else(|| new_board.columns.iter().find(|c| idea_ok(&c.id)).map(|c| c.id.clone()))
                    .unwrap_or_else(|| new_board.columns[0].id.clone())
            } else {
                new_board.columns[0].id.clone()
            }
        });
        t.column = target;
        t.column_since = now;
    }
    p.board = new_board;
    Ok(())
}

/// Reads the answer of `gh pr list --json number,state,isDraft,url --limit 1`.
/// Ok(None): the branch has no pull request.
pub fn parse_pr_json(text: &str, checked_at: u64) -> Result<Option<PrInfo>> {
    let v: serde_json::Value = serde_json::from_str(text.trim())?;
    let list = v.as_array().ok_or_else(|| anyhow!("gh: resposta inesperada"))?;
    let Some(pr) = list.first() else { return Ok(None) };
    let number = pr.get("number").and_then(|n| n.as_u64()).ok_or_else(|| anyhow!("gh: PR sem número"))? as u32;
    let draft = pr.get("isDraft").and_then(|d| d.as_bool()).unwrap_or(false);
    let state = match pr.get("state").and_then(|s| s.as_str()).unwrap_or("").to_ascii_uppercase().as_str() {
        "MERGED" => PrState::Merged,
        "CLOSED" => PrState::Closed,
        _ if draft => PrState::Draft,
        _ => PrState::Open,
    };
    let url = pr.get("url").and_then(|u| u.as_str()).unwrap_or("").to_string();
    Ok(Some(PrInfo { number, state, url, checked_at }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Agent, Draft, Location, Project, Task};

    fn project() -> Project {
        Project {
            id: "p".into(),
            name: "shop".into(),
            location: Location::Local { path: "/x".into() },
            base_branch: "main".into(),
            git: true,
            board: Board::default(),
            repos: vec![],
        }
    }

    fn task(id: &str) -> Task {
        Task {
            id: id.into(),
            project_id: "p".into(),
            title: id.into(),
            prompt: String::new(),
            branch: format!("raya/{id}"),
            worktree: format!("/w/{id}"),
            agent: Agent::Codex,
            port: 3100,
            install_deps: false,
            created_at: 50,
            started: false,
            own_session: true,
            draft: None,
            column: String::new(),
            column_since: 0,
            pinned: false,
            pr: None,
            in_project: false,
            after: None,
            repos: vec![],
        }
    }

    fn state(tasks: Vec<Task>) -> AppState {
        AppState { projects: vec![project()], tasks, ..Default::default() }
    }

    fn col(st: &AppState, id: &str) -> String {
        st.tasks.iter().find(|t| t.id == id).unwrap().column.clone()
    }

    #[test]
    fn default_board() {
        let b = Board::default();
        let ids: Vec<&str> = b.columns.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, DEFAULT_COLUMN_IDS);
        let rules: Vec<_> = b.columns.iter().filter_map(|c| c.rule).collect();
        for (i, r) in rules.iter().enumerate() {
            assert!(!rules[i + 1..].contains(r), "rule {r:?} twice");
        }
        assert_eq!(rules.len(), 4);
        assert!(b.columns.iter().all(|c| c.name.is_empty() && valid_color(&c.color)));
    }

    #[test]
    fn old_state_loads() {
        let old = r#"{"projects":[{"id":"p","name":"shop","location":{"kind":"windows","path":"C:\\shop"},"base_branch":"main"}],
            "tasks":[{"id":"t","project_id":"p","title":"x","branch":"raya/x","worktree":"C:\\w","agent":"claude","port":3100,"install_deps":false,"created_at":7,"started":true}]}"#;
        let mut st: AppState = serde_json::from_str(old).unwrap();
        assert_eq!(st.projects[0].board, Board::default());
        let t = &st.tasks[0];
        assert!(t.draft.is_none() && t.column.is_empty() && !t.pinned && t.pr.is_none());
        assert!(migrate(&mut st));
        assert_eq!(st.tasks[0].column, "review");
        assert_eq!(st.tasks[0].column_since, 7);
        // Saved and loaded again: everything new survives.
        let again: AppState = serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
        assert_eq!(again.tasks[0].column, "review");
        assert_eq!(again.projects[0].board, Board::default());
    }

    #[test]
    fn migrate_places_every_card_once() {
        let mut idea = task("idea");
        idea.draft = Some(Draft::default());
        let mut done = task("done");
        done.started = true;
        let fresh = task("fresh");
        let mut lost = task("lost");
        lost.column = "gone".into();
        let mut placed = task("placed");
        placed.column = "waiting".into();
        placed.column_since = 99;
        let mut st = state(vec![idea, done, fresh, lost, placed]);
        assert!(migrate(&mut st));
        assert_eq!(col(&st, "idea"), "backlog");
        assert_eq!(col(&st, "done"), "review");
        assert_eq!(col(&st, "fresh"), "progress");
        assert_eq!(col(&st, "lost"), "progress");
        assert_eq!(col(&st, "placed"), "waiting");
        assert_eq!(st.tasks.iter().find(|t| t.id == "placed").unwrap().column_since, 99);
        assert_eq!(st.tasks[0].column_since, 50);
        assert!(!migrate(&mut st), "second run changes nothing");
    }

    #[test]
    fn statuses_move_cards() {
        let mut t = task("t");
        t.column = "progress".into();
        t.column_since = 1;
        let mut st = state(vec![t]);
        assert!(!apply_status(&mut st, "t", "working", 10), "already there");
        assert_eq!(st.tasks[0].column_since, 1);
        assert!(apply_status(&mut st, "t", "waiting", 20));
        assert_eq!((col(&st, "t"), st.tasks[0].column_since), ("waiting".into(), 20));
        assert!(apply_status(&mut st, "t", "done", 30));
        assert_eq!(col(&st, "t"), "review");
        assert!(!apply_status(&mut st, "t", "idle", 40));
        assert!(!apply_status(&mut st, "t", "done", 50));
        assert_eq!((col(&st, "t"), st.tasks[0].column_since), ("review".into(), 30));
        assert!(!apply_status(&mut st, "nope", "done", 50));
        // No column with that rule: nothing moves.
        st.projects[0].board.columns.retain(|c| c.rule != Some(ColumnRule::Waiting));
        assert!(!apply_status(&mut st, "t", "waiting", 60));
        assert_eq!(col(&st, "t"), "review");
    }

    #[test]
    fn hand_placed_cards() {
        let mut t = task("t");
        t.column = "review".into();
        let mut st = state(vec![t]);
        move_task(&mut st, "t", "done", 5).unwrap();
        assert!(st.tasks[0].pinned);
        assert_eq!((col(&st, "t"), st.tasks[0].column_since), ("done".into(), 5));
        // A finished turn does not take it out of Feito.
        assert!(!apply_status(&mut st, "t", "done", 6));
        assert_eq!(col(&st, "t"), "done");
        // New work does.
        assert!(apply_status(&mut st, "t", "working", 7));
        assert_eq!(col(&st, "t"), "progress");
        assert!(!st.tasks[0].pinned);
        // Pinned in the very column the status points to: only the mark goes.
        move_task(&mut st, "t", "waiting", 8).unwrap();
        assert!(apply_status(&mut st, "t", "waiting", 9));
        assert!(!st.tasks[0].pinned);
        assert_eq!(st.tasks[0].column_since, 8);
        assert!(move_task(&mut st, "t", "nope", 9).is_err());
    }

    #[test]
    fn ideas_start_through_start_only() {
        let mut t = task("t");
        t.draft = Some(Draft::default());
        t.column = "backlog".into();
        let mut st = state(vec![t]);
        assert!(move_task(&mut st, "t", "progress", 1).is_err());
        assert!(move_task(&mut st, "t", "done", 1).is_ok());
        assert!(!apply_status(&mut st, "t", "working", 2));
    }

    #[test]
    fn editing_columns() {
        let mut a = task("a");
        a.column = "waiting".into();
        let mut b = task("b");
        b.column = "backlog".into();
        let mut idea = task("idea");
        idea.column = "backlog".into();
        idea.draft = Some(Draft::default());
        let mut st = state(vec![a, b, idea]);
        let mut cols = Board::default().columns;

        // Validation.
        assert!(set_columns(&mut st, "p", vec![], 1).is_err());
        assert!(set_columns(&mut st, "p", (0..13).map(|i| Column { id: format!("c{i}"), name: "x".into(), color: "#fff".into(), rule: None }).collect(), 1).is_err());
        let mut twice = cols.clone();
        twice[4].rule = Some(ColumnRule::Done);
        assert!(set_columns(&mut st, "p", twice, 1).is_err());
        // Every column ruled by an agent state: jotted-down tasks would have nowhere to wait.
        let ruled = vec![
            Column { id: "a".into(), name: "A".into(), color: "#fff".into(), rule: Some(ColumnRule::Working) },
            Column { id: "b".into(), name: "B".into(), color: "#fff".into(), rule: Some(ColumnRule::Done) },
        ];
        assert!(set_columns(&mut st, "p", ruled, 1).is_err());
        let mut unnamed = cols.clone();
        unnamed.push(Column { id: String::new(), name: " ".into(), color: "#fff".into(), rule: None });
        assert!(set_columns(&mut st, "p", unnamed, 1).is_err());
        let mut bad_color = cols.clone();
        bad_color[0].color = "red;x".into();
        assert!(set_columns(&mut st, "p", bad_color, 1).is_err());

        // A new column gets an id; removing "waiting" sends its cards to "progress" (before it).
        cols.push(Column { id: String::new(), name: "QA".into(), color: "#123456".into(), rule: None });
        cols.retain(|c| c.id != "waiting");
        set_columns(&mut st, "p", cols, 2).unwrap();
        let board = &st.projects[0].board;
        assert_eq!(board.columns.len(), 5);
        assert!(!board.columns[4].id.is_empty());
        assert_eq!((col(&st, "a"), st.tasks[0].column_since), ("progress".into(), 2));

        // Removing the first column: its cards go to the new first column; an idea never
        // lands in a column that means "running".
        let cols: Vec<Column> = st.projects[0].board.columns.iter().filter(|c| c.id != "backlog").cloned().collect();
        set_columns(&mut st, "p", cols, 3).unwrap();
        assert_eq!(col(&st, "b"), "progress");
        assert_eq!(col(&st, "idea"), "done");
        assert!(set_columns(&mut st, "nope", Board::default().columns, 4).is_err());
    }

    #[test]
    fn reads_pull_requests() {
        assert_eq!(parse_pr_json("[]\n", 1).unwrap(), None);
        let open = parse_pr_json(r#"[{"isDraft":true,"number":12,"state":"OPEN","url":"https://github.com/a/b/pull/12"}]"#, 5).unwrap().unwrap();
        assert_eq!((open.number, open.state, open.url.as_str(), open.checked_at), (12, PrState::Draft, "https://github.com/a/b/pull/12", 5));
        let open = parse_pr_json(r#"[{"isDraft":false,"number":3,"state":"OPEN","url":"u"}]"#, 5).unwrap().unwrap();
        assert_eq!(open.state, PrState::Open);
        let merged = parse_pr_json(r#"[{"isDraft":false,"number":4,"state":"MERGED","url":"u"}]"#, 5).unwrap().unwrap();
        assert_eq!(merged.state, PrState::Merged);
        let closed = parse_pr_json(r#"[{"isDraft":true,"number":5,"state":"CLOSED","url":"u"}]"#, 5).unwrap().unwrap();
        assert_eq!(closed.state, PrState::Closed);
        assert!(parse_pr_json("not json", 1).is_err());
    }
}
