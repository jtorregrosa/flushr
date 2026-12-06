//! Element tree → rule model, with validation.
//!
//! Errors are isolated at the smallest unit: a broken action drops its option, a broken
//! cleaner-level element (label, running detector, variable) drops the cleaner. Anything whose
//! `os` does not match Windows is skipped silently, as is an option whose actions were all
//! skipped that way and a cleaner left with no options.

use std::collections::HashSet;

use flushr_core::rules::{
    Action, ActionKind, BUILTIN_VARS, Cleaner, CleanerId, CleanerOption, CommandAttrs,
    CommandError, EntryKind, Filter, OptionId, PathTemplate, Pattern, ProjectMatch,
    RunningDetector, Search, Var, VarValue, os_matches_windows,
};

use crate::report::{IssueReason, RuleIssue};
use crate::xml::Elem;

/// A validation failure at a given line.
struct Fault {
    line: usize,
    reason: IssueReason,
}

type Checked<T> = Result<T, Fault>;

fn fault(elem: &Elem, reason: IssueReason) -> Fault {
    Fault {
        line: elem.line,
        reason,
    }
}

fn missing_attr(elem: &Elem, attribute: &str) -> Fault {
    fault(
        elem,
        IssueReason::MissingAttribute {
            element: elem.name.clone(),
            attribute: attribute.into(),
        },
    )
}

fn invalid_attr(elem: &Elem, attribute: &str, value: &str) -> Fault {
    fault(
        elem,
        IssueReason::InvalidAttribute {
            element: elem.name.clone(),
            attribute: attribute.into(),
            value: value.into(),
        },
    )
}

fn required_attr<'e>(elem: &'e Elem, attribute: &str) -> Checked<&'e str> {
    elem.attr(attribute)
        .ok_or_else(|| missing_attr(elem, attribute))
}

/// Whether the element's `os` attribute (if any) matches Windows.
fn for_windows(elem: &Elem) -> bool {
    elem.attr("os").is_none_or(os_matches_windows)
}

fn parse_bool(elem: &Elem, attribute: &str) -> Checked<bool> {
    match elem.attr(attribute) {
        None => Ok(false),
        Some(v) if v.eq_ignore_ascii_case("true") => Ok(true),
        Some(v) if v.eq_ignore_ascii_case("false") => Ok(false),
        Some(v) => Err(invalid_attr(elem, attribute, v)),
    }
}

fn parse_template(elem: &Elem, raw: &str) -> Checked<PathTemplate> {
    PathTemplate::parse(raw).map_err(|e| {
        fault(
            elem,
            IssueReason::InvalidPath {
                path: raw.to_owned(),
                error: e.to_string(),
            },
        )
    })
}

/// Collects issues for one file.
pub(crate) struct Converter<'a> {
    file: &'a str,
    issues: &'a mut Vec<RuleIssue>,
}

impl<'a> Converter<'a> {
    pub(crate) fn new(file: &'a str, issues: &'a mut Vec<RuleIssue>) -> Self {
        Self { file, issues }
    }

    fn report(&mut self, cleaner: Option<&CleanerId>, option: Option<&OptionId>, f: Fault) {
        self.issues.push(RuleIssue {
            file: self.file.to_owned(),
            line: f.line,
            cleaner: cleaner.cloned(),
            option: option.cloned(),
            reason: f.reason,
        });
    }

    /// Converts a root element. `None` when the cleaner is not for Windows or was rejected.
    pub(crate) fn cleaner(&mut self, root: &Elem) -> Option<Cleaner> {
        if root.name != "cleaner" {
            let reason = IssueReason::NotACleaner {
                element: root.name.clone(),
            };
            self.report(None, None, fault(root, reason));
            return None;
        }
        let id = match required_attr(root, "id") {
            Ok(id) => CleanerId::new(id),
            Err(f) => {
                self.report(None, None, f);
                return None;
            }
        };
        if !for_windows(root) {
            return None;
        }
        match self.cleaner_body(&id, root) {
            Ok(cleaner) => cleaner,
            Err(f) => {
                self.report(Some(&id), None, f);
                None
            }
        }
    }

    fn cleaner_body(&mut self, id: &CleanerId, root: &Elem) -> Checked<Option<Cleaner>> {
        let mut label = None;
        let mut description = None;
        let mut running = Vec::new();
        let mut vars = Vec::new();
        let mut option_elems = Vec::new();

        for child in &root.children {
            match child.name.as_str() {
                "label" => set_once(root, child, &mut label)?,
                "description" => set_once(root, child, &mut description)?,
                "running" => {
                    if let Some(detector) = running_detector(child)? {
                        running.push(detector);
                    }
                }
                "var" => vars.push(var(child)?),
                "option" => option_elems.push(child),
                "localizations" => {}
                other => {
                    let reason = IssueReason::UnknownElement {
                        parent: root.name.clone(),
                        element: other.to_owned(),
                    };
                    return Err(fault(child, reason));
                }
            }
        }
        let label = label.ok_or_else(|| {
            fault(
                root,
                IssueReason::MissingElement {
                    parent: "cleaner".into(),
                    element: "label".into(),
                },
            )
        })?;

        let declared: HashSet<&str> = vars
            .iter()
            .map(|v: &Var| v.name.as_str())
            .chain(BUILTIN_VARS.iter().copied())
            .collect();
        let mut options: Vec<CleanerOption> = Vec::new();
        for elem in option_elems {
            let option_id = elem.attr("id").map(OptionId::new);
            match option(elem, &declared) {
                Ok(Some(option)) => {
                    if options.iter().any(|o| o.id == option.id) {
                        let id_ref = Some(&option.id);
                        self.report(Some(id), id_ref, fault(elem, IssueReason::DuplicateOption));
                    } else {
                        options.push(option);
                    }
                }
                Ok(None) => {}
                Err(f) => self.report(Some(id), option_id.as_ref(), f),
            }
        }
        if options.is_empty() {
            return Ok(None);
        }

        Ok(Some(Cleaner {
            id: id.clone(),
            label,
            description,
            running,
            vars,
            options,
        }))
    }
}

/// Stores the trimmed text of a child that may appear only once.
fn set_once(parent: &Elem, child: &Elem, slot: &mut Option<String>) -> Checked<()> {
    if slot.is_some() {
        let reason = IssueReason::DuplicateElement {
            parent: parent.name.clone(),
            element: child.name.clone(),
        };
        return Err(fault(child, reason));
    }
    *slot = Some(child.trimmed_text().to_owned());
    Ok(())
}

fn running_detector(elem: &Elem) -> Checked<Option<RunningDetector>> {
    let kind = required_attr(elem, "type")?;
    let same_user = parse_bool(elem, "same_user")?;
    if !matches!(kind, "exe" | "pathname") {
        return Err(invalid_attr(elem, "type", kind));
    }
    if !for_windows(elem) {
        return Ok(None);
    }
    let text = elem.trimmed_text();
    Ok(Some(if kind == "exe" {
        RunningDetector::Exe {
            name: text.to_owned(),
            same_user,
        }
    } else {
        RunningDetector::Path(parse_template(elem, text)?)
    }))
}

/// A variable keeps its name even when none of its values is for Windows, so paths that use it
/// stay valid (they simply expand to nothing).
fn var(elem: &Elem) -> Checked<Var> {
    let name = required_attr(elem, "name")?.to_owned();
    let mut values = Vec::new();
    for child in &elem.children {
        if child.name != "value" {
            let reason = IssueReason::UnknownElement {
                parent: "var".into(),
                element: child.name.clone(),
            };
            return Err(fault(child, reason));
        }
        if !for_windows(child) {
            continue;
        }
        let text = child.trimmed_text();
        values.push(match child.attr("search") {
            None => VarValue::Literal(parse_template(child, text)?),
            Some("glob") => VarValue::Glob(parse_template(child, text)?),
            Some("winreg") => VarValue::WinReg {
                key: required_attr(child, "path")?.to_owned(),
                name: child.attr("name").map(str::to_owned),
            },
            Some(other) => return Err(invalid_attr(child, "search", other)),
        });
    }
    Ok(Var { name, values })
}

fn option(elem: &Elem, declared: &HashSet<&str>) -> Checked<Option<CleanerOption>> {
    let id = OptionId::new(required_attr(elem, "id")?);
    if !for_windows(elem) {
        return Ok(None);
    }
    let mut label = None;
    let mut description = None;
    let mut warning = None;
    let mut action_elems = Vec::new();
    for child in &elem.children {
        match child.name.as_str() {
            "label" => set_once(elem, child, &mut label)?,
            "description" => set_once(elem, child, &mut description)?,
            "warning" => set_once(elem, child, &mut warning)?,
            "action" => action_elems.push(child),
            other => {
                let reason = IssueReason::UnknownElement {
                    parent: "option".into(),
                    element: other.to_owned(),
                };
                return Err(fault(child, reason));
            }
        }
    }
    let missing = |element: &str| {
        fault(
            elem,
            IssueReason::MissingElement {
                parent: "option".into(),
                element: element.into(),
            },
        )
    };
    let label = label.ok_or_else(|| missing("label"))?;
    let description = description.ok_or_else(|| missing("description"))?;
    if action_elems.is_empty() {
        return Err(fault(elem, IssueReason::EmptyOption));
    }

    let mut actions = Vec::new();
    for action_elem in action_elems {
        if for_windows(action_elem) {
            actions.push(action(action_elem, declared)?);
        }
    }
    if actions.is_empty() {
        return Ok(None);
    }
    Ok(Some(CleanerOption {
        id,
        label,
        description,
        warning,
        detect: Vec::new(),
        actions,
    }))
}

/// The project part of a `flushr.project` action: a plain relative path below the project
/// folder, and plain names for `marker` (wildcards allowed) and `inside`.
fn project_match(elem: &Elem, path: Option<&PathTemplate>) -> Checked<ProjectMatch> {
    let raw = path.map(PathTemplate::raw).unwrap_or_default();
    let plain_relative = !raw.is_empty()
        && !raw.starts_with(['\\', '/'])
        && !raw.contains([':', '%', '*', '?', '[', '$'])
        && raw
            .split(['\\', '/'])
            .all(|part| !part.is_empty() && part != "." && part != "..");
    if !plain_relative {
        return Err(invalid_attr(elem, "path", raw));
    }
    let name = |attribute: &str, wildcards: bool| -> Checked<Option<String>> {
        match elem.attr(attribute) {
            None => Ok(None),
            Some(value)
                if value.is_empty()
                    || value.contains(['\\', '/', ':', '%', '$'])
                    || (!wildcards && value.contains(['*', '?', '['])) =>
            {
                Err(invalid_attr(elem, attribute, value))
            }
            Some(value) => Ok(Some(value.to_owned())),
        }
    };
    Ok(ProjectMatch {
        marker: name("marker", true)?,
        inside: name("inside", false)?,
    })
}

fn action(elem: &Elem, declared: &HashSet<&str>) -> Checked<Action> {
    let command = required_attr(elem, "command")?;
    let attrs = CommandAttrs {
        name: elem.attr("name"),
        address: elem.attr("address"),
        section: elem.attr("section"),
        parameter: elem.attr("parameter"),
    };
    let kind = ActionKind::from_command(command, attrs).map_err(|error| match error {
        CommandError::Unknown => fault(
            elem,
            IssueReason::UnknownCommand {
                command: command.to_owned(),
            },
        ),
        CommandError::MissingAttribute(attribute) => missing_attr(elem, attribute),
    })?;
    let unsupported = matches!(kind, ActionKind::Unsupported { .. });
    if matches!(kind, ActionKind::Native(_)) {
        for attribute in ["search", "path"] {
            if let Some(value) = elem.attr(attribute) {
                return Err(invalid_attr(elem, attribute, value));
            }
        }
    }
    let pathless = unsupported || matches!(kind, ActionKind::Native(_));

    let search = match elem.attr("search") {
        Some(v) => Some(Search::from_attr(v).ok_or_else(|| invalid_attr(elem, "search", v))?),
        None if kind.needs_search() => return Err(missing_attr(elem, "search")),
        None => None,
    };

    let path = match elem.attr("path") {
        Some(raw) => {
            let template = parse_template(elem, raw)?;
            if let Some(name) = template.referenced_vars().find(|v| !declared.contains(v)) {
                return Err(fault(
                    elem,
                    IssueReason::UndefinedVariable {
                        name: name.to_owned(),
                    },
                ));
            }
            Some(template)
        }
        None if pathless || search == Some(Search::Deep) => None,
        None => return Err(missing_attr(elem, "path")),
    };

    let project = if search == Some(Search::Project) {
        Some(project_match(elem, path.as_ref())?)
    } else {
        None
    };

    let pattern = |attribute: &str| -> Checked<Option<Pattern>> {
        elem.attr(attribute)
            .map(|src| {
                Pattern::new(src).map_err(|e| {
                    let reason = IssueReason::InvalidRegex {
                        attribute: attribute.into(),
                        error: e.to_string(),
                    };
                    fault(elem, reason)
                })
            })
            .transpose()
    };
    let kind_filter = match elem.attr("type") {
        None => None,
        Some("f") => Some(EntryKind::File),
        Some("d") => Some(EntryKind::Dir),
        Some(other) => return Err(invalid_attr(elem, "type", other)),
    };
    let filter = Filter {
        regex: pattern("regex")?,
        nregex: pattern("nregex")?,
        wholeregex: pattern("wholeregex")?,
        nwholeregex: pattern("nwholeregex")?,
        kind: kind_filter,
        exclude: Vec::new(),
    };

    Ok(Action {
        kind,
        search,
        path,
        filter,
        project,
    })
}
