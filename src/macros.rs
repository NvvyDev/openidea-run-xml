use crate::skip_reason::SkipReason;
use std::convert::Infallible;

pub fn expand_path(text: &str, project_root: &str) -> Result<String, SkipReason> {
    expand(text, |name| project_macro(name, project_root).ok_or_else(|| SkipReason::UnknownMacro(name.to_owned())))
}

pub fn expand_script(text: &str, project_root: &str) -> String {
    let Ok(expanded) =
        expand::<Infallible>(text, |name| Ok(project_macro(name, project_root).unwrap_or_else(|| format!("${name}$"))));
    expanded
}

fn project_macro(name: &str, project_root: &str) -> Option<String> {
    matches!(name, "PROJECT_DIR" | "ProjectFileDir" | "ContentRoot").then(|| project_root.to_owned())
}

fn expand<E>(text: &str, value_of: impl Fn(&str) -> Result<String, E>) -> Result<String, E> {
    let (mut expanded, mut rest) = (String::new(), text);
    while let Some((before, name, after)) = next_macro(rest) {
        expanded.push_str(before);
        expanded.push_str(&value_of(name)?);
        rest = after;
    }
    Ok(expanded + rest)
}

fn next_macro(text: &str) -> Option<(&str, &str, &str)> {
    let start = text.find('$')?;
    let (name, after) = text[start + 1..].split_once('$')?;
    if is_macro_name(name) {
        return Some((&text[..start], name, after));
    }
    let (before, name, after) = next_macro(&text[start + 1..])?;
    Some((&text[..start + 1 + before.len()], name, after))
}

fn is_macro_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_the_project_directory_in_a_path() {
        assert_eq!(expand_path("$PROJECT_DIR$/scripts", "/work/demo"), Ok("/work/demo/scripts".into()));
    }

    #[test]
    fn replaces_every_project_directory_alias() {
        let expanded = expand_path("$ProjectFileDir$ $ContentRoot$", "/work/demo");

        assert_eq!(expanded, Ok("/work/demo /work/demo".into()));
    }

    #[test]
    fn leaves_dollar_signs_that_form_no_macro() {
        assert_eq!(expand_path("$5 a$b $PROJECT_DIR$", "/work/demo"), Ok("$5 a$b /work/demo".into()));
    }

    #[test]
    fn refuses_a_path_with_the_user_home_macro() {
        let expanded = expand_path("$USER_HOME$/elsewhere", "/work/demo");

        assert_eq!(expanded, Err(SkipReason::UnknownMacro("USER_HOME".into())));
    }

    #[test]
    fn keeps_unknown_macros_in_script_text() {
        let expanded = expand_script("cd $PROJECT_DIR$ && echo $MAVEN_REPOSITORY$", "/work/demo");

        assert_eq!(expanded, "cd /work/demo && echo $MAVEN_REPOSITORY$");
    }
}
