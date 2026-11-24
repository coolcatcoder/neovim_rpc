use std::{
    env::{VarError, var},
    io::Error as IoError,
    os::unix::net::UnixStream,
};

use rmp::{
    decode::{read_array_len, read_int, read_nil},
    encode::{RmpWrite, ValueWriteError, write_array_len, write_str, write_uint},
};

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

    pub fn testing_reading(&mut self) {
        let array_len = read_array_len(&mut self.stream).unwrap();
        assert_eq!(array_len, 4);
        let message_type: u8 = read_int(&mut self.stream).unwrap();
        assert_eq!(message_type, 1);
        let message_id: u32 = read_int(&mut self.stream).unwrap();
        read_nil(&mut self.stream).unwrap();
        read_nil(&mut self.stream).unwrap();

        //panic!("message_id: {message_id}");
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
        // From this we can deduce that there should only be one plugin per unix stream.
        // That or we run all rust plugins from this one plugin.
        // I think we can do the former by using startserver from vimscript and then getting lua to
        // run the rust program and pass via args the unixstream address created by startserver.
        let mut neovim = Neovim::connect().unwrap();

        neovim.testing();

        //let mut neovim_two = Neovim::connect().unwrap();

        //neovim.testing_better();

        //neovim.testing_reading();
        //neovim_two.testing_reading();
    }
}
