use std::{
    env::{VarError, var},
    io::Error as IoError,
    os::unix::net::UnixStream,
};

use rmp::encode::{RmpWrite, ValueWriteError, write_array_len, write_str, write_uint};

pub enum Message {
    Request {
        id: u32,
        method: String,
        arguments: (),
    },
    Response {
        id: u32,
        error: Option<()>,
        result: Option<()>,
    },
}
impl Message {}

struct NeovimMethod<'a, T: ArgumentRecursion> {
    neovim: &'a mut Neovim,
    identifier: &'a str,
    arguments: T,
}
// Make a trait with an associated type. GAT. That type can be a future for async, or just T for
// non-async. All functions wrap their return in the GAT. Something Something.
impl<'a, T: ArgumentRecursion> NeovimMethod<'a, T> {
    fn arg<New: RmpSerialize>(self, new: New) -> NeovimMethod<'a, (New, T)> {
        NeovimMethod {
            neovim: self.neovim,
            identifier: self.identifier,
            arguments: self.arguments.append(new),
        }
    }

    fn execute(self) -> Result<(), ValueWriteError<<UnixStream as RmpWrite>::Error>> {
        // Start array of length 4.
        write_array_len(&mut self.neovim.stream, 4)?;
        // index 0: type
        write_uint(&mut self.neovim.stream, 0)?;
        // index 1: msgid
        eprintln!("WARNING: msgid is always 0.");
        write_uint(&mut self.neovim.stream, 0)?;
        // index 2: method
        write_str(&mut self.neovim.stream, self.identifier)?;
        // index 3: params
        write_array_len(&mut self.neovim.stream, T::LENGTH)?;
        self.arguments.write(&mut self.neovim.stream)
    }
}

trait RmpSerialize {
    fn write<W: RmpWrite>(self, writer: &mut W) -> Result<(), ValueWriteError<W::Error>>;
}
impl RmpSerialize for &str {
    fn write<W: RmpWrite>(self, writer: &mut W) -> Result<(), ValueWriteError<W::Error>> {
        write_str(writer, self)
    }
}

trait ArgumentRecursion: Sized {
    const LENGTH: u32;

    fn append<New>(self, new: New) -> (New, Self) {
        (new, self)
    }

    fn write<W: RmpWrite>(self, writer: &mut W) -> Result<(), ValueWriteError<W::Error>>;
}
impl<T: RmpSerialize, Previous: ArgumentRecursion> ArgumentRecursion for (T, Previous) {
    const LENGTH: u32 = 1 + Previous::LENGTH;

    fn write<W: RmpWrite>(self, writer: &mut W) -> Result<(), ValueWriteError<W::Error>> {
        self.0.write(writer)?;
        self.1.write(writer)
    }
}
// The end of the line. Denotes an empty list of arguments.
impl ArgumentRecursion for () {
    const LENGTH: u32 = 0;

    fn write<W: RmpWrite>(self, _: &mut W) -> Result<(), ValueWriteError<W::Error>> {
        Ok(())
    }
}

pub struct Neovim {
    stream: UnixStream,
}
impl Neovim {
    pub fn connect() -> Result<Self, ConnectionError> {
        let address = var("NVIM").map_err(ConnectionError::VarError)?;
        let stream = UnixStream::connect(address).map_err(ConnectionError::IoError)?;
        Ok(Self { stream })
    }

    fn method<'a>(&'a mut self, identifier: &'a str) -> NeovimMethod<'a, ()> {
        NeovimMethod {
            neovim: self,
            identifier,
            arguments: (),
        }
    }

    pub fn testing(&mut self) {
        write_array_len(&mut self.stream, 4).unwrap();

        let mut wrong = Neovim::connect().unwrap();
        wrong.testing_better();
        //write_nil(&mut wrong.stream).unwrap();

        write_uint(&mut self.stream, 0).unwrap();
        write_uint(&mut self.stream, 0).unwrap();
        write_str(&mut self.stream, "nvim_command").unwrap();
        write_array_len(&mut self.stream, 1).unwrap();
        write_str(&mut self.stream, "!touch test_file_a").unwrap();
    }

    pub fn testing_better(&mut self) {
        self.method("nvim_command")
            .arg("!touch test_file_b")
            .execute()
            .unwrap();
    }
}

#[derive(Debug)]
pub enum ConnectionError {
    VarError(VarError),
    IoError(IoError),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection() {
        let mut neovim = Neovim::connect().unwrap();

        neovim.testing();

        //let mut neovim_two = Neovim::connect().unwrap();

        //neovim.testing_better();

        //neovim.testing_reading();
        //neovim_two.testing_reading();
    }
}
