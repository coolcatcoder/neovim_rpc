use std::{env, fs::File, io::Write as _, path::PathBuf};

fn main() {
    return;
    let mut file_path: PathBuf = env::var_os("OUT_DIR").unwrap().into();
    file_path.push("run.vim");

    let Ok(mut file) = File::create_new(file_path) else {
        return;
    };

    write!(
        file,
        "let address = serverstart()\n!~/.config/nvim/plugin/rust_plugins/target/release/rust_plugins"
    ).unwrap();
}
