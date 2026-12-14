#![warn(clippy::too_many_lines)]

mod docker;
mod export;
mod gradle;
mod gradle_properties;
mod host_limits;
mod macros;
mod mapping;
mod model;
mod params;
mod run_xml;
mod shell;
mod skip_reason;

use openidea_plugin::{
    Error, ExecutionConfigurations, Invocation, Plugin, PluginExecutionConfiguration, register_plugin,
};

#[derive(Default)]
pub struct RunXml;

impl Plugin for RunXml {
    fn run_command(&mut self, id: &str, _: &Invocation, _: Option<&str>) -> Result<Option<String>, Error> {
        Err(Error::NotFound(id.into()))
    }
}

impl ExecutionConfigurations for RunXml {
    fn execution_configurations(&mut self, project_root: &str) -> Vec<PluginExecutionConfiguration> {
        export::configurations(project_root)
    }
}

register_plugin!(RunXml, execution_configurations);
