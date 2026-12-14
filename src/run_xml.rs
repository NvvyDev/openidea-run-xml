use crate::model::{Configuration, Kind};
use roxmltree::{Document, Node};

pub fn parse(xml: &str) -> Result<Vec<Configuration>, roxmltree::Error> {
    let document = Document::parse(xml)?;
    Ok(document.descendants().filter(|node| node.has_tag_name("configuration")).map(configuration).collect())
}

fn configuration(node: Node) -> Configuration {
    Configuration {
        name: node.attribute("name").unwrap_or_default().to_owned(),
        kind: kind(node),
        options: node.descendants().filter_map(named_option).collect(),
        lists: node.descendants().filter_map(named_list).collect(),
        env: node.descendants().filter_map(variable).collect(),
    }
}

fn kind(node: Node) -> Kind {
    match node.attribute("type").unwrap_or_default() {
        "GradleRunConfiguration" => Kind::Gradle,
        "ShConfigurationType" => Kind::Shell,
        "docker-deploy" => Kind::Docker(deployment(node)),
        other => Kind::Other(other.to_owned()),
    }
}

fn deployment(node: Node) -> Option<String> {
    node.children().find(|child| child.has_tag_name("deployment"))?.attribute("type").map(str::to_owned)
}

fn named_option(node: Node) -> Option<(String, String)> {
    let name = node.attribute("name").filter(|_| node.has_tag_name("option"))?;
    Some((name.to_owned(), node.attribute("value")?.to_owned()))
}

fn named_list(node: Node) -> Option<(String, Vec<String>)> {
    let name = node.attribute("name").filter(|_| node.has_tag_name("option"))?;
    let values = values(node);
    (!values.is_empty()).then(|| (name.to_owned(), values))
}

fn values(option: Node) -> Vec<String> {
    option.descendants().skip(1).filter_map(|node| node.attribute("value")).map(str::to_owned).collect()
}

fn variable(node: Node) -> Option<(String, String)> {
    let name = match node.tag_name().name() {
        "env" => node.attribute("name"),
        "entry" => node.attribute("key"),
        _ => None,
    }?;
    Some((name.to_owned(), node.attribute("value").unwrap_or_default().to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn only(xml: &str) -> Configuration {
        parse(xml).unwrap().remove(0)
    }

    #[test]
    fn reads_the_name_of_a_configuration() {
        let configuration = only(include_str!("../tests/fixtures/gradle-tasks.run.xml"));

        assert_eq!(configuration.name, "Unit Tests");
    }

    #[test]
    fn recognises_a_gradle_configuration() {
        let configuration = only(include_str!("../tests/fixtures/gradle-tasks.run.xml"));

        assert_eq!(configuration.kind, Kind::Gradle);
    }

    #[test]
    fn recognises_a_shell_script_configuration() {
        let configuration = only(include_str!("../tests/fixtures/shell-file.run.xml"));

        assert_eq!(configuration.kind, Kind::Shell);
    }

    #[test]
    fn keeps_the_type_of_an_unsupported_configuration() {
        let configuration = only(include_str!("../tests/fixtures/spring-boot.run.xml"));

        assert_eq!(configuration.kind, Kind::Other("SpringBootApplicationConfigurationType".into()));
    }

    fn docker_compose() -> Configuration {
        only(include_str!("../tests/fixtures/docker-compose.run.xml"))
    }

    #[test]
    fn recognises_a_docker_configuration_with_its_deployment() {
        assert_eq!(docker_compose().kind, Kind::Docker(Some("docker-compose.yml".into())));
    }

    #[test]
    fn recognises_a_docker_configuration_without_a_deployment() {
        let xml = r#"<configuration name="Image" type="docker-deploy"><method v="2" /></configuration>"#;

        assert_eq!(only(xml).kind, Kind::Docker(None));
    }

    #[test]
    fn reads_the_docker_compose_env_file_list() {
        assert_eq!(docker_compose().list("envFilePaths"), ["$PROJECT_DIR$/dev/local.env"]);
    }

    #[test]
    fn reads_named_options_with_their_values() {
        let configuration = only(include_str!("../tests/fixtures/gradle-tasks.run.xml"));

        assert_eq!(configuration.option("scriptParameters"), Some("--continue -Psuite=\"smoke tests\""));
    }

    #[test]
    fn treats_an_option_without_a_value_as_missing() {
        let configuration = only(include_str!("../tests/fixtures/gradle-subproject.run.xml"));

        assert_eq!(configuration.option("vmOptions"), None);
    }

    #[test]
    fn reads_the_gradle_task_names_in_order() {
        let configuration = only(include_str!("../tests/fixtures/gradle-tasks.run.xml"));

        assert_eq!(configuration.list("taskNames"), ["test", "check"]);
    }

    #[test]
    fn reads_the_gradle_environment_map() {
        let configuration = only(include_str!("../tests/fixtures/gradle-tasks.run.xml"));

        assert_eq!(configuration.env, [("SAMPLE_MODE".to_owned(), "fast".to_owned())]);
    }

    #[test]
    fn reads_the_shell_script_environment() {
        let configuration = only(include_str!("../tests/fixtures/shell-file.run.xml"));

        assert_eq!(configuration.env, [("SAMPLE_LEVEL".to_owned(), "debug".to_owned())]);
    }

    #[test]
    fn rejects_a_file_that_is_not_valid_xml() {
        let result = parse(include_str!("../tests/fixtures/invalid.run.xml"));

        assert!(result.is_err());
    }
}
