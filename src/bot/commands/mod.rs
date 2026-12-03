mod help;
mod keywords;
mod watch;

use super::{Data, Error};

pub fn all() -> Vec<poise::Command<Data, Error>> {
    vec![help::help(), keywords::keywords(), watch::watch()]
}
