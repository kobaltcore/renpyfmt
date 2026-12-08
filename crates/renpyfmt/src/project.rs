use std::fs;
use std::path::{Path, PathBuf};

use renpyfmt_core::custom::Registration;
use renpyfmt_core::discovery::{Discovery, discover};

use crate::discover_files;

pub(super) fn game_root(directory: &Path) -> Option<&Path> {
    directory
        .ancestors()
        .find(|path| path.file_name().is_some_and(|name| name == "game"))
}

pub(super) fn directory_root(directory: &Path) -> PathBuf {
    if let Some(game) = game_root(directory) {
        return game.to_path_buf();
    }
    let game = directory.join("game");
    if fs::symlink_metadata(&game).is_ok_and(|metadata| metadata.is_dir()) {
        game
    } else {
        directory.to_path_buf()
    }
}

pub(super) struct Project {
    root: PathBuf,
    order: LoadOrder,
    sources: Vec<Source>,
}

struct Source {
    path: PathBuf,
    order: LoadKey,
    discovery: Result<Discovery, String>,
}

impl Project {
    pub(super) fn load(root: PathBuf) -> Result<Self, String> {
        let order = LoadOrder {
            libs: regular_file(&root.join("libs/libs.txt")),
            mods: regular_file(&root.join("mods/mods.txt")),
        };
        let mut sources = Vec::new();
        for path in discover_files(&root)? {
            let relative = path.strip_prefix(&root).expect("discovered under project");
            if !loaded_by_renpy(relative) || shadowed_by_python(&path) {
                continue;
            }
            let discovery = fs::read_to_string(&path)
                .map(|source| discover(&source))
                .map_err(|error| error.to_string());
            if discovery.as_ref().is_ok_and(|discovery| {
                discovery.registrations.is_empty() && discovery.unresolved.is_empty()
            }) {
                continue;
            }
            sources.push(Source {
                order: order.key(relative),
                path,
                discovery,
            });
        }
        sources.sort_by(|left, right| left.order.cmp(&right.order));
        Ok(Self {
            root,
            order,
            sources,
        })
    }

    pub(super) fn registrations_for(
        &self,
        target: &Path,
        display: &Path,
    ) -> Result<Vec<Registration>, String> {
        let Ok(relative) = target.strip_prefix(&self.root) else {
            return Ok(Vec::new());
        };
        if target.extension().is_none_or(|ext| ext != "rpy") || !loaded_by_renpy(relative) {
            return Ok(Vec::new());
        }

        let order = self.order.key(relative);
        let mut registrations = Vec::new();
        // Ren'Py parses a file before running its early Python. Registrations
        // made in this file are visible only to files loaded after it.
        for source in self
            .sources
            .iter()
            .take_while(|source| source.order < order)
        {
            let discovery = source.discovery.as_ref().map_err(|error| {
                format!(
                    "{}: cannot inspect earlier script {} for custom statements: {error}",
                    display.display(),
                    source.path.display(),
                )
            })?;
            if let Some(diagnostic) = discovery.unresolved.first() {
                return Err(format!(
                    "{}: {}:{diagnostic}",
                    display.display(),
                    source.path.display(),
                ));
            }
            registrations.extend(discovery.registrations.iter().cloned());
        }
        Ok(registrations)
    }
}

fn regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}

fn loaded_by_renpy(path: &Path) -> bool {
    !path.starts_with("cache")
        && !path.starts_with("saves")
        && !path
            .iter()
            .any(|component| component.to_string_lossy().starts_with('.'))
}

fn shadowed_by_python(path: &Path) -> bool {
    let mut name = path.file_stem().expect(".rpy suffix checked").to_owned();
    name.push("_ren.py");
    regular_file(&path.with_file_name(name))
}

struct LoadOrder {
    libs: bool,
    mods: bool,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct LoadKey {
    priority: u8,
    sort_key: String,
    name: String,
}

impl LoadOrder {
    fn key(&self, relative: &Path) -> LoadKey {
        // Ren'Py's script.py sorts extensionless script names as strings with
        // slash separators, with special priority buckets for libs and mods.
        let stem = relative.with_extension("");
        let name = stem
            .iter()
            .map(|part| part.to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        let (priority, package) = if self.libs && name.starts_with("libs/") {
            (0, true)
        } else if self.mods && name.starts_with("mods/") {
            (2, true)
        } else {
            (1, false)
        };
        let sort_key = if package {
            let package_path = name.split_once('/').unwrap().1;
            package_path
                .split_once('/')
                .map_or(package_path, |(_, inner)| inner)
        } else {
            &name
        };
        LoadKey {
            priority: priority * 2 + u8::from(sort_key >= "A"),
            sort_key: sort_key.to_owned(),
            name,
        }
    }
}
