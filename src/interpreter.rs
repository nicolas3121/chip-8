use crate::screen::ScreenState;
use std::fs;

const MEMSIZE: usize = 4096;
const NREGISTERS: usize = 16;
const STACK_SIZE: usize = 16;
const PC_START: usize = 0x200;

pub struct Interpreter {
    mem: Vec<u8>,
    registers: [u8; NREGISTERS],
    index_register: usize,
    program_counter: usize,
    stack_pointer: usize,
    stack: [usize; STACK_SIZE],
}

impl Interpreter {
    pub fn new() -> Interpreter {
        let mut mem = vec![0; MEMSIZE];
        let rom = fs::read("./roms/2-ibm-logo.ch8").unwrap();
        mem[0x200..].iter_mut().zip(rom).for_each(|(m, r)| *m = r);
        let registers = [0; NREGISTERS];
        let index_register = 0;
        let program_counter = PC_START;
        let stack_pointer = 0;
        let stack = [0; STACK_SIZE];
        Self {
            mem,
            registers,
            index_register,
            program_counter,
            stack_pointer,
            stack,
        }
    }
    pub fn execute(&mut self, screen: &mut ScreenState) {
        loop {
            let instr: [u8; 2] = self.mem[self.program_counter..self.program_counter + 2]
                .try_into()
                .unwrap();
            let nibbles = nibbles(instr);
            println!("{:#x}, {:#x}, {:#x}, {:#x}", nibbles[0], nibbles[1], nibbles[2], nibbles[3]);
            self.program_counter += 2;
            match nibbles {
                [0x0, 0, 0xE, 0] => screen.clear(),
                [0x6, x, ..] => self.registers[x as usize] = instr[1],
                [0xA, n, ..] => self.index_register = ((n as usize) << 8) | instr[1] as usize,
                [0x7, x, ..] => self.registers[x as usize] += instr[1],
                [0xD, x, y, n] => {
                    println!("{x}, {y}");
                    self.registers[0xF] = screen.draw_sprite(
                        [self.registers[x as usize] as u32, self.registers[y as usize] as u32],
                        &self.mem[self.index_register..self.index_register + n as usize],
                    )
                }
                [1, n, ..] => self.program_counter = ((n as usize) << 8) | instr[1] as usize,
                _ => {
                    println!("{} {nibbles:?}", self.program_counter - 2);
                    panic!();
                }
            }
        }
    }
}

fn nibbles(instr: [u8; 2]) -> [u8; 4] {
    const nibble: u8 = 0b00001111;
    [
        (instr[0] >> 4) & nibble,
        instr[0] & nibble,
        (instr[1] >> 4) & nibble,
        instr[1] & nibble,
    ]
}
