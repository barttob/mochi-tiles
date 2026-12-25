//! The command line.

use std::path::PathBuf;

use tiles_core::layout::Layout;

pub const USAGE: &str = "\
Usage:
  mochi-tiles plan                         say where the open windows would go; moves nothing
      --layout <dwindle|master|monocle>    another layout than the settings'
      --picture <file.png>                 draw the main screen's plan too
      --config <file>                      settings other than %APPDATA%\\MochiTiles\\tiles.toml
  mochi-tiles check [file]                 say what is wrong with the settings
  mochi-tiles render                       draw every layout as PNG files, with sample windows
      --light  --scale <percent>  --out <folder>
  mochi-tiles help";

#[derive(Debug, PartialEq)]
pub enum Role {
    Plan(Plan),
    Render(Render),
    Check { config: Option<PathBuf> },
    Help,
}

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub layout: Option<Layout>,
    pub picture: Option<PathBuf>,
    pub config: Option<PathBuf>,
}

#[derive(Debug, PartialEq)]
pub struct Render {
    pub light: bool,
    pub scale: f32,
    pub out: PathBuf,
}

pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Role, String> {
    let mut arguments = arguments.into_iter();
    let role = arguments.next().unwrap_or_else(|| "help".into());
    let mut out = match role.as_str() {
        "plan" => Role::Plan(Plan::default()),
        "render" => Role::Render(Render { light: false, scale: 1.0, out: r"target\render".into() }),
        "check" => Role::Check { config: None },
        "help" | "--help" | "-h" => return Ok(Role::Help),
        other => return Err(format!("there is no role {other}")),
    };
    while let Some(argument) = arguments.next() {
        let mut value = || arguments.next().ok_or(format!("{argument} needs a value"));
        match (&mut out, argument.as_str()) {
            (Role::Plan(plan), "--layout") => {
                let name = value()?;
                plan.layout = Some(Layout::parse(&name).ok_or(format!("there is no layout {name}"))?);
            }
            (Role::Plan(plan), "--picture") => plan.picture = Some(value()?.into()),
            (Role::Plan(plan), "--config") => plan.config = Some(value()?.into()),
            (Role::Render(render), "--light") => render.light = true,
            (Role::Render(render), "--out") => render.out = value()?.into(),
            (Role::Render(render), "--scale") => {
                let percent = value()?.parse::<u16>().ok().filter(|percent| (50..=400).contains(percent));
                render.scale = f32::from(percent.ok_or("--scale must be from 50 to 400")?) / 100.0;
            }
            (Role::Check { config: config @ None }, path) if !path.starts_with("--") => *config = Some(path.into()),
            (_, other) => return Err(format!("{role} does not know {other}")),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Result<Role, String> {
        parse(line.split_whitespace().map(str::to_string))
    }

    #[test]
    fn reads_roles_and_their_own_options() {
        let plan = Plan { layout: Some(Layout::Master), picture: Some("a.png".into()), config: None };
        assert_eq!(read("plan --layout master --picture a.png"), Ok(Role::Plan(plan)));
        assert_eq!(read("check x.toml"), Ok(Role::Check { config: Some("x.toml".into()) }));
        assert_eq!(read(""), Ok(Role::Help));
        for wrong in ["tile", "plan --light", "plan --layout spiral", "check a b", "render --scale 5", "plan --config"]
        {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }
}
