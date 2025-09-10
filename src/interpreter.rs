use fastrand::Rng;
use std::time::Duration;
use std::time::Instant;
use winit::keyboard::KeyCode;

use crate::screen::ScreenState;
use std::fs;
use std::thread;

const MEMSIZE: usize = 4096;
const NREGISTERS: usize = 16;
const STACK_SIZE: usize = 16;
const PC_START: usize = 0x200;
const CYCLE_FREQ: u32 = 200;

const SPRITES: [u8; 5 * 16] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0, 0x20, 0x60, 0x20, 0x20, 0x70, 0xF0, 0x10, 0xF0, 0x80, 0xF0, 0xF0,
    0x10, 0xF0, 0x10, 0xF0, 0x90, 0x90, 0xF0, 0x10, 0x10, 0xF0, 0x80, 0xF0, 0x10, 0xF0, 0xF0, 0x80,
    0xF0, 0x90, 0xF0, 0xF0, 0x10, 0x20, 0x40, 0x40, 0xF0, 0x90, 0xF0, 0x90, 0xF0, 0xF0, 0x90, 0xF0,
    0x10, 0xF0, 0xF0, 0x90, 0xF0, 0x90, 0x90, 0xE0, 0x90, 0xE0, 0x90, 0xE0, 0xF0, 0x80, 0x80, 0x80,
    0xF0, 0xE0, 0x90, 0x90, 0x90, 0xE0, 0xF0, 0x80, 0xF0, 0x80, 0xF0, 0xF0, 0x80, 0xF0, 0x80, 0x80,
];

pub struct Interpreter {
    mem: Vec<u8>,
    registers: [u8; NREGISTERS],
    index_register: usize,
    program_counter: usize,
    stack_pointer: usize,
    stack: [usize; STACK_SIZE],
    keypad: [bool; 16],
    state: State,
    last_key_pressed: Option<u8>,
    rng: Rng,
    delay_timer: u128,
    delay_start: Instant,
    sound_timer: u128,
    sound_start: Instant,
    cycle_start: Instant,
    cycle_counter: u32,
}

impl Interpreter {
    pub fn new() -> Interpreter {
        let mut mem = vec![0; MEMSIZE];
        let rom = fs::read("./tests/Airplane.ch8").unwrap();
        mem.iter_mut().zip(SPRITES).for_each(|(m, r)| *m = r);
        mem[0x200..].iter_mut().zip(rom).for_each(|(m, r)| *m = r);
        let registers = [0; NREGISTERS];
        let index_register = 0;
        let program_counter = PC_START;
        let stack_pointer = 0;
        let stack = [0; STACK_SIZE];
        let keypad = [false; 16];
        let state = State::Running;
        let last_key_pressed = None;
        let rng = Rng::new();
        let delay_timer = 0;
        let delay_start = Instant::now();
        let sound_timer = 0;
        let sound_start = Instant::now();
        Self {
            mem,
            registers,
            index_register,
            program_counter,
            stack_pointer,
            stack,
            keypad,
            state,
            last_key_pressed,
            rng,
            delay_timer,
            delay_start,
            sound_timer,
            sound_start,
            cycle_counter: 0,
            cycle_start: Instant::now(),
        }
    }
    pub fn execute(&mut self, screen: &mut ScreenState) {
        // handle sound timer
        self.sound_timer = self.sound_timer.saturating_sub(self.sound_start.elapsed().as_micros());
        self.sound_start = Instant::now();
        // execute
        let instr: [u8; 2] = self.mem[self.program_counter..self.program_counter + 2]
            .try_into()
            .unwrap();
        self.program_counter += 2;
        match nibbles(instr) {
            [0x0, 0x0, 0xE, 0x0] => screen.clear(),
            [0x0, 0x0, 0xE, 0xE] => {
                self.program_counter = self.stack[self.stack_pointer];
                self.stack_pointer -= 1;
            }
            [0x1, nnn @ ..] => self.program_counter = nnn_into(nnn),
            [0x2, nnn @ ..] => {
                self.stack_pointer += 1;
                self.stack[self.stack_pointer] = self.program_counter;
                self.program_counter = nnn_into(nnn);
            }
            [0x3, x, nn @ ..] => {
                if self.registers[x as usize] == nn_into(nn) {
                    self.program_counter += 2;
                }
            }
            [0x4, x, nn @ ..] => {
                if self.registers[x as usize] != nn_into(nn) {
                    self.program_counter += 2;
                }
            }
            [0x5, x, y, 0x0] => {
                if self.registers[x as usize] == self.registers[y as usize] {
                    self.program_counter += 2;
                }
            }
            [0x6, x, nn @ ..] => self.registers[x as usize] = nn_into(nn),
            [0x7, x, nn @ ..] => {
                let vx = self.registers[x as usize];
                let (res, carry) = vx.overflowing_add(nn_into(nn));
                self.registers[x as usize] = res;
                self.registers[0xF] = carry.into();
            }
            [0x8, x, y, 0x0] => self.registers[x as usize] = self.registers[y as usize],
            [0x8, x, y, 0x1] => {
                let vx = self.registers[x as usize];
                let vy = self.registers[y as usize];
                self.registers[x as usize] = vx | vy;
            }
            [0x8, x, y, 0x2] => {
                let vx = self.registers[x as usize];
                let vy = self.registers[y as usize];
                self.registers[x as usize] = vx & vy;
                self.registers[0xF] = 0;
            }
            [0x8, x, y, 0x3] => {
                let vx = self.registers[x as usize];
                let vy = self.registers[y as usize];
                self.registers[x as usize] = vx ^ vy;
                self.registers[0xF] = 0;
            }
            [0x8, x, y, 0x4] => {
                let vx = self.registers[x as usize];
                let vy = self.registers[y as usize];
                let (res, carry) = vx.overflowing_add(vy);
                self.registers[x as usize] = res;
                self.registers[0xF] = carry.into();
            }
            [0x8, x, y, 0x5] => {
                let vx = self.registers[x as usize];
                let vy = self.registers[y as usize];
                let (res, borrow) = vx.overflowing_sub(vy);
                self.registers[x as usize] = res;
                self.registers[0xF] = (!borrow).into();
            }
            [0x8, x, y, 0x6] => {
                let vy = self.registers[y as usize];
                self.registers[x as usize] = vy >> 1;
                self.registers[0xF] = vy & 1;
            }
            [0x8, x, y, 0x7] => {
                let vx = self.registers[x as usize];
                let vy = self.registers[y as usize];
                let (res, borrow) = vy.overflowing_sub(vx);
                self.registers[x as usize] = res;
                self.registers[0xF] = (!borrow).into();
            }
            [0x8, x, y, 0xE] => {
                let vy = self.registers[y as usize];
                self.registers[x as usize] = vy << 1;
                self.registers[0xF] = vy >> 7;
            }
            [0x9, x, y, 0x0] => {
                if self.registers[x as usize] != self.registers[y as usize] {
                    self.program_counter += 2;
                }
            }
            [0xA, nnn @ ..] => self.index_register = nnn_into(nnn),
            [0xB, nnn @ ..] => {
                let nnn = nnn_into(nnn);
                self.program_counter = nnn + self.registers[0] as usize;
            }
            [0xC, x, nn @ ..] => {
                let kk = self.rng.u8(0..=0xFF);
                self.registers[x as usize] = kk & nn_into(nn);
            }
            [0xD, x, y, n] => {
                self.registers[0xF] = screen.draw_sprite(
                    [
                        self.registers[x as usize] as u32,
                        self.registers[y as usize] as u32,
                    ],
                    &self.mem[self.index_register..self.index_register + n as usize],
                );
                thread::sleep(Duration::from_micros((16667 - (self.cycle_start.elapsed().as_micros() % 16667)).try_into().unwrap()));
            }
            [0xE, x, 0x9, 0xE] => {
                if self.keypad[self.registers[x as usize] as usize] {
                    self.program_counter += 2;
                }
            }
            [0xE, x, 0xA, 0x1] => {
                if !self.keypad[self.registers[x as usize] as usize] {
                    self.program_counter += 2;
                }
            }
            [0xF, x, 0x0, 0x7] => {
                self.delay_timer = self
                    .delay_timer
                    .saturating_sub(self.delay_start.elapsed().as_micros());
                self.delay_start = Instant::now();
                self.registers[x as usize] = (self.delay_timer / 16667) as u8;
            }
            [0xF, x, 0x0, 0xA] => {
                self.program_counter -= 2;
                match (self.state, self.last_key_pressed) {
                    (State::Running, _) => {
                        self.state = State::Waiting;
                        self.last_key_pressed = None
                    }
                    (State::Waiting, Some(key)) => {
                        if !self.keypad[key as usize] {
                            // wait until key is released
                            self.state = State::Running;
                            self.registers[x as usize] = key;
                            self.program_counter += 2;
                        }
                    }
                    _ => (),
                }
            }
            [0xF, x, 0x1, 0x5] => {
                self.delay_timer = self.registers[x as usize] as u128 * 16667;
                self.delay_start = Instant::now();
            }
            [0xF, x, 0x1, 0x8] => {
                self.sound_timer = self.registers[x as usize] as u128 * 16667;
                self.sound_start = Instant::now();
            }
            [0xF, x, 0x1, 0xE] => self.index_register += self.registers[x as usize] as usize,
            [0xF, x, 0x2, 0x9] => self.index_register = 5 * self.registers[x as usize] as usize,
            [0xF, x, 0x3, 0x3] => {
                let i = self.index_register;
                let vx = self.registers[x as usize];
                self.mem[i] = vx / 100;
                self.mem[i + 1] = (vx % 100) / 10;
                self.mem[i + 2] = vx % 10;
            }
            [0xF, x, 0x5, 0x5] => {
                for (m, v) in self
                    .mem
                    .iter_mut()
                    .skip(self.index_register)
                    .zip(self.registers.iter().take(x as usize + 1))
                {
                    *m = *v;
                }
                self.index_register += x as usize + 1;
            }
            [0xF, x, 0x6, 0x5] => {
                for (v, m) in self
                    .registers
                    .iter_mut()
                    .take(x as usize + 1)
                    .zip(self.mem.iter().skip(self.index_register))
                {
                    *v = *m;
                }
                self.index_register += x as usize + 1;
            }
            _ => {
                println!("{:#x} {:#x}", instr[0], instr[1]);
                panic!();
            }
        }
    }
    pub fn handle_key(&mut self, code: KeyCode, is_pressed: bool) {
        if let Some(key) = code_to_key(code) {
            if is_pressed {
                self.last_key_pressed = Some(key);
            }
            self.keypad[key as usize] = is_pressed;
        }
    }
}

struct Instruction {
    instr: [u8; 2],
}

impl Instruction {
    const nibble: u8 = 0b00001111;
    fn new(instr: [u8; 2]) -> Self {
        Self { instr }
    }
    fn nibbles(&self) -> [u8; 4] {
        [
            (self.instr[0] >> 4) & Self::nibble,
            self.instr[0] & Self::nibble,
            (self.instr[1] >> 4) & Self::nibble,
            self.instr[1] & Self::nibble,
        ]
    }
    fn nn(&self) -> u8 {
        self.instr[1]
    }
    fn nnn(&self) -> usize {
        (((self.instr[0] & Self::nibble) as usize) << 8) | self.instr[1] as usize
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

fn nn_into(nn: [u8; 2]) -> u8 {
    (nn[0] << 4) | nn[1]
}
fn nnn_into(nnn: [u8; 3]) -> usize {
    ((nnn[0] as usize) << 8) | nn_into(nnn[1..].try_into().unwrap()) as usize
}

fn code_to_key(code: KeyCode) -> Option<u8> {
    match code {
        KeyCode::Digit1 => Some(0x1),
        KeyCode::Digit2 => Some(0x2),
        KeyCode::Digit3 => Some(0x3),
        KeyCode::Digit4 => Some(0xc),
        KeyCode::KeyQ => Some(0x4),
        KeyCode::KeyW => Some(0x5),
        KeyCode::KeyE => Some(0x6),
        KeyCode::KeyR => Some(0xD),
        KeyCode::KeyA => Some(0x7),
        KeyCode::KeyS => Some(0x8),
        KeyCode::KeyD => Some(0x9),
        KeyCode::KeyF => Some(0xE),
        KeyCode::KeyZ => Some(0xA),
        KeyCode::KeyX => Some(0x0),
        KeyCode::KeyC => Some(0xB),
        KeyCode::KeyV => Some(0xF),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
enum State {
    Running,
    Waiting,
}
