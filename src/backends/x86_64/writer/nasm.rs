use std::io::{self, Write};

use crate::backends::x86_64::writer::{
    arg::{Arg, ArgSize, Mem, Scale},
    reg::Reg,
};

pub struct Nasm<O> {
    o: O,
}
impl<O: Write> Nasm<O> {
    pub fn new(o: O) -> Self {
        Self { o }
    }

    pub fn default_rel(&mut self) -> io::Result<()> {
        writeln!(self.o, "default rel")?;
        Ok(())
    }
    pub fn spacing(&mut self) -> io::Result<()> {
        writeln!(self.o)?;
        Ok(())
    }
    pub fn label(&mut self, label: &str) -> io::Result<()> {
        writeln!(self.o, "{label}:")?;
        Ok(())
    }
    pub fn ext_symbol(&mut self, label: &str) -> io::Result<()> {
        writeln!(self.o, "extern {label}")?;
        Ok(())
    }
    pub fn global(&mut self, label: &str) -> io::Result<()> {
        writeln!(self.o, "global {label}")?;
        Ok(())
    }
    pub fn text(&mut self) -> io::Result<()> {
        writeln!(self.o, "section .text")?;
        Ok(())
    }
    pub fn data(&mut self) -> io::Result<()> {
        writeln!(self.o, "section .data")?;
        Ok(())
    }
    pub fn bss(&mut self) -> io::Result<()> {
        writeln!(self.o, "section .bss")?;
        Ok(())
    }
    pub fn resb(&mut self, bytes: u64, label: Option<&str>) -> io::Result<()> {
        if let Some(label) = label {
            writeln!(self.o, "{label} resb {bytes}")?;
        } else {
            writeln!(self.o, "    resb {bytes}")?;
        }
        Ok(())
    }
    pub fn db(&mut self, bytes: &[u8], label: Option<&str>) -> io::Result<()> {
        if let Some(label) = label {
            write!(self.o, "{label} db ")?;
        } else {
            write!(self.o, "    db ")?;
        }

        let mut comma = false;
        for byte in bytes {
            if comma {
                write!(self.o, ", ")?;
            }
            write!(self.o, "{byte}")?;
            comma = true;
        }

        writeln!(self.o)?;
        Ok(())
    }
    pub fn comment(&mut self, comment: &str) -> io::Result<()> {
        writeln!(self.o, "    ; {comment}")?;
        Ok(())
    }

    fn print_arg<'a>(&mut self, a: impl Into<Arg<'a>>) -> io::Result<()> {
        let a = a.into();
        match a {
            Arg::Reg(reg) => self.print_reg(reg)?,
            Arg::Int(value) => write!(self.o, "{value}")?,
            Arg::Label(label) => write!(self.o, "{label}")?,
            Arg::Mem(mem) => self.print_mem(mem)?,
        }

        Ok(())
    }
    fn print_reg(&mut self, reg: Reg) -> io::Result<()> {
        use super::reg::*;
        let name = match reg {
            AL => "al",
            AX => "ax",
            EAX => "eax",
            RAX => "rax",
            BL => "bl",
            BX => "bx",
            EBX => "ebx",
            RBX => "rbx",
            CL => "cl",
            CX => "cx",
            ECX => "ecx",
            RCX => "rcx",
            DL => "dl",
            DX => "dx",
            EDX => "edx",
            RDX => "rdx",
            DIL => "dil",
            DI => "di",
            EDI => "edi",
            RDI => "rdi",
            SIL => "sil",
            SI => "si",
            ESI => "esi",
            RSI => "rsi",
            BPL => "bpl",
            BP => "bp",
            EBP => "ebp",
            RBP => "rbp",
            SPL => "spl",
            SP => "sp",
            ESP => "esp",
            RSP => "rsp",
            R8B => "r8b",
            R8W => "r8w",
            R8D => "r8d",
            R8 => "r8",
            R9B => "r9b",
            R9W => "r9w",
            R9D => "r9d",
            R9 => "r9",
            R10B => "r10b",
            R10W => "r10w",
            R10D => "r10d",
            R10 => "r10",
            R11B => "r11b",
            R11W => "r11w",
            R11D => "r11d",
            R11 => "r11",
            R12B => "r12b",
            R12W => "r12w",
            R12D => "r12d",
            R12 => "r12",
            R13B => "r13b",
            R13W => "r13w",
            R13D => "r13d",
            R13 => "r13",
            R14B => "r14b",
            R14W => "r14w",
            R14D => "r14d",
            R14 => "r14",
            R15B => "r15b",
            R15W => "r15w",
            R15D => "r15d",
            R15 => "r15",
        };
        write!(self.o, "{name}")?;

        Ok(())
    }
    fn print_mem(&mut self, mem: Mem) -> io::Result<()> {
        if let Some(size) = mem.size {
            self.print_argsize(size)?;
            write!(self.o, " ")?;
        }

        let mut needs_plus = false;
        write!(self.o, "[ ")?;

        if let Some(label) = mem.label {
            needs_plus = true;
            write!(self.o, "{label}")?;
        }
        if let Some(base) = mem.base {
            if needs_plus {
                write!(self.o, " + ")?;
            }
            needs_plus = true;
            self.print_reg(base)?;
        }
        if let Some((index, scale)) = mem.index {
            if needs_plus {
                write!(self.o, " + ")?;
            }
            needs_plus = true;
            self.print_reg(index)?;
            if scale != Scale::One {
                write!(self.o, " * ")?;
                self.print_scale(scale)?;
            }
        }
        if mem.offset != 0 {
            if needs_plus && mem.offset < 0 {
                write!(self.o, " - ")?;
            } else if needs_plus {
                write!(self.o, " + ")?;
            } else if mem.offset < 0 {
                write!(self.o, "-")?;
            }
            write!(self.o, "{}", mem.offset.unsigned_abs())?;
        }

        write!(self.o, " ]")?;

        Ok(())
    }
    fn print_argsize(&mut self, size: ArgSize) -> io::Result<()> {
        let name = match size {
            ArgSize::Byte => "byte",
            ArgSize::Word => "word",
            ArgSize::Double => "dword",
            ArgSize::Quad => "qword",
        };
        write!(self.o, "{name}")?;
        Ok(())
    }
    fn print_scale(&mut self, scale: Scale) -> io::Result<()> {
        let name = match scale {
            Scale::One => "1",
            Scale::Two => "2",
            Scale::Four => "4",
            Scale::Eight => "8",
        };
        write!(self.o, "{name}")?;
        Ok(())
    }
    fn print_cc(&mut self, cc: Cc) -> io::Result<()> {
        let name = match cc {
            Cc::A => "a",
            Cc::Ae => "ae",
            Cc::B => "b",
            Cc::Be => "be",
            Cc::E => "e",
            Cc::Ne => "ne",
            Cc::G => "g",
            Cc::Ge => "ge",
            Cc::L => "l",
            Cc::Le => "le",
        };
        write!(self.o, "{name}")?;
        Ok(())
    }

    fn print_rep_prefix(&mut self) -> io::Result<()> {
        write!(self.o, "    rep ")?;
        Ok(())
    }

    fn print_nullary_instr(&mut self, name: &str) -> io::Result<()> {
        writeln!(self.o, "    {name}")?;
        Ok(())
    }
    fn print_binary_instr<'a, 'b>(
        &mut self,
        name: &str,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        write!(self.o, "    {name} ")?;
        self.print_arg(dst)?;
        write!(self.o, ", ")?;
        self.print_arg(src)?;
        writeln!(self.o)?;

        Ok(())
    }
    fn print_binary_cc_instr<'a, 'b>(
        &mut self,
        cc: Cc,
        name: &str,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        write!(self.o, "    {name}")?;
        self.print_cc(cc)?;
        write!(self.o, " ")?;
        self.print_arg(dst)?;
        write!(self.o, ", ")?;
        self.print_arg(src)?;
        writeln!(self.o)?;

        Ok(())
    }
    fn print_unary_instr<'a>(&mut self, name: &str, dst: impl Into<Arg<'a>>) -> io::Result<()> {
        write!(self.o, "    {name} ")?;
        self.print_arg(dst)?;
        writeln!(self.o)?;
        Ok(())
    }
    fn print_unary_cc_instr<'a>(
        &mut self,
        name: &str,
        cc: Cc,
        dst: impl Into<Arg<'a>>,
    ) -> io::Result<()> {
        write!(self.o, "    {name}")?;
        self.print_cc(cc)?;
        write!(self.o, " ")?;
        self.print_arg(dst)?;
        writeln!(self.o)?;

        Ok(())
    }

    pub fn add<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("add", dst, src)
    }
    pub fn and<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("and", dst, src)
    }
    pub fn call<'a>(&mut self, dst: impl Into<Arg<'a>>) -> io::Result<()> {
        self.print_unary_instr("call", dst)
    }
    pub fn cmp<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("cmp", dst, src)
    }
    pub fn cwd(&mut self) -> io::Result<()> {
        self.print_nullary_instr("cwd")
    }
    pub fn cdq(&mut self) -> io::Result<()> {
        self.print_nullary_instr("cdq")
    }
    pub fn cqo(&mut self) -> io::Result<()> {
        self.print_nullary_instr("cqo")
    }
    pub fn div<'a>(&mut self, src: impl Into<Arg<'a>>) -> io::Result<()> {
        self.print_unary_instr("div", src)
    }
    pub fn idiv<'a>(&mut self, src: impl Into<Arg<'a>>) -> io::Result<()> {
        self.print_unary_instr("div", src)
    }
    pub fn imul2<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("imul", dst, src)
    }
    pub fn jcc<'a>(&mut self, cc: Cc, dst: impl Into<Arg<'a>>) -> io::Result<()> {
        self.print_unary_cc_instr("j", cc, dst)
    }
    pub fn jmp<'a>(&mut self, dst: impl Into<Arg<'a>>) -> io::Result<()> {
        self.print_unary_instr("jmp", dst)
    }
    pub fn lea<'b>(&mut self, dst: Reg, src: Mem<'b>) -> io::Result<()> {
        self.print_binary_instr("lea", dst, src)
    }
    pub fn mov<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("mov", dst, src)
    }
    pub fn cmov<'a, 'b>(
        &mut self,
        cc: Cc,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_cc_instr(cc, "cmov", dst, src)
    }
    pub fn movsx<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("movsx", dst, src)
    }
    pub fn movzx<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("movzx", dst, src)
    }
    pub fn neg<'a>(&mut self, dst: impl Into<Arg<'a>>) -> io::Result<()> {
        self.print_unary_instr("neg", dst)
    }
    pub fn not<'a>(&mut self, dst: impl Into<Arg<'a>>) -> io::Result<()> {
        self.print_unary_instr("not", dst)
    }
    pub fn or<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("or", dst, src)
    }
    pub fn pop<'a>(&mut self, dst: impl Into<Arg<'a>>) -> io::Result<()> {
        self.print_unary_instr("pop", dst)
    }
    pub fn push<'a>(&mut self, dst: impl Into<Arg<'a>>) -> io::Result<()> {
        self.print_unary_instr("push", dst)
    }
    pub fn ret(&mut self) -> io::Result<()> {
        self.print_nullary_instr("ret")
    }
    pub fn rep_movsb(&mut self) -> io::Result<()> {
        self.print_rep_prefix()?;
        writeln!(self.o, "movsb")?;
        Ok(())
    }
    pub fn rep_movsw(&mut self) -> io::Result<()> {
        self.print_rep_prefix()?;
        writeln!(self.o, "movsw")?;
        Ok(())
    }
    pub fn rep_movsd(&mut self) -> io::Result<()> {
        self.print_rep_prefix()?;
        writeln!(self.o, "movsd")?;
        Ok(())
    }
    pub fn rep_movsq(&mut self) -> io::Result<()> {
        self.print_rep_prefix()?;
        writeln!(self.o, "movsq")?;
        Ok(())
    }
    pub fn rep_stosb(&mut self) -> io::Result<()> {
        self.print_rep_prefix()?;
        writeln!(self.o, "stosb")?;
        Ok(())
    }
    pub fn rep_stosw(&mut self) -> io::Result<()> {
        self.print_rep_prefix()?;
        writeln!(self.o, "stosw")?;
        Ok(())
    }
    pub fn rep_stosd(&mut self) -> io::Result<()> {
        self.print_rep_prefix()?;
        writeln!(self.o, "stosd")?;
        Ok(())
    }
    pub fn rep_stosq(&mut self) -> io::Result<()> {
        self.print_rep_prefix()?;
        writeln!(self.o, "stosq")?;
        Ok(())
    }
    pub fn rcl<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("rcl", dst, src)
    }
    pub fn rcr<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("rcr", dst, src)
    }
    pub fn rol<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("rol", dst, src)
    }
    pub fn ror<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("ror", dst, src)
    }
    pub fn sar<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("sar", dst, src)
    }
    pub fn setcc<'a>(&mut self, cc: Cc, dst: impl Into<Arg<'a>>) -> io::Result<()> {
        self.print_unary_cc_instr("set", cc, dst)
    }

    pub fn shl<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("shl", dst, src)
    }
    pub fn shr<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("shr", dst, src)
    }
    pub fn syscall(&mut self) -> io::Result<()> {
        self.print_nullary_instr("syscall")
    }
    pub fn sub<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("sub", dst, src)
    }
    pub fn xor<'a, 'b>(
        &mut self,
        dst: impl Into<Arg<'a>>,
        src: impl Into<Arg<'b>>,
    ) -> io::Result<()> {
        self.print_binary_instr("xor", dst, src)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Cc {
    A,
    Ae,
    B,
    Be,
    E,
    Ne,
    G,
    Ge,
    L,
    Le,
}

fn is_ascii_printable(c: u8) -> bool {
    c > 32 && c < 128 && c != b'\"'
}
