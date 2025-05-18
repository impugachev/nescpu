use bitflags::bitflags;
use crate::opcodes::OPCODES_MAP;

bitflags! {
    pub struct Status: u8 {
        const Carry            = 1 << 0;
        const Zero             = 1 << 1;
        const InterruptDisable = 1 << 2;
        const Decimal          = 1 << 3;
        const B                = 1 << 4;
        const AlwaysOne        = 1 << 5;
        const Overflow         = 1 << 6;
        const Negative         = 1 << 7;
    }
}

impl Default for Status {
    fn default() -> Self {
        Status::AlwaysOne
    }
}

pub enum Instruction {
    ADC, // Add with Carry
    AND, // Logical AND
    ASL, // Arithmetic Shift Left
    BCC, // Branch if Carry Clear
    BCS, // Branch if Carry Set
    BEQ, // Branch if Equal
    BIT, // Bit Test
    BMI, // Branch if Minus
    BNE, // Branch if Not Equal
    BPL, // Branch if Positive
    BRK, // Force Interrupt
    BVC, // Branch if Overflow Clear
    BVS, // Branch if Overflow Set
    CLC, // Clear Carry Flag
    CLD, // Clear Decimal Mode
    CLI, // Clear Interrupt Disable
    CLV, // Clear Overflow Flag
    CMP, // Compare
    CPX, // Compare X Register
    CPY, // Compare Y Register
    DEC, // Decrement Memory
    DEX, // Decrement X Register
    DEY, // Decrement Y Register
    EOR, // Exclusive OR
    INC, // Increment Memory
    INX, // Increment X Register
    INY, // Increment Y Register
    JMP, // Jump
    JSR, // Jump to Subroutine
    LDA, // Load Accumulator
    LDX, // Load X Register
    LDY, // Load Y Register
    LSR, // Logical Shift Right
    NOP, // No Operation
    ORA, // Logical Inclusive OR
    PHA, // Push Accumulator
    PHP, // Push Processor Status
    PLA, // Pull Accumulator
    PLP, // Pull Processor Status
    ROL, // Rotate Left
    ROR, // Rotate Right
    RTI, // Return from Interrupt
    RTS, // Return from Subroutine
    SBC, // Subtract with Carry
    SEC, // Set Carry Flag
    SED, // Set Decimal Flag
    SEI, // Set Interrupt Disable
    STA, // Store Accumulator
    STX, // Store X Register
    STY, // Store Y Register
    TAX, // Transfer Accumulator to X
    TAY, // Transfer Accumulator to Y
    TSX, // Transfer Stack Pointer to X
    TXA, // Transfer X to Accumulator
    TXS, // Transfer X to Stack Pointer
    TYA, // Transfer Y to Accumulator
}

#[derive(Debug)]
#[allow(non_camel_case_types)]
pub enum AddressingMode {
   Immediate,
   ZeroPage,
   ZeroPage_X,
   ZeroPage_Y,
   Absolute,
   Absolute_X,
   Absolute_Y,
   Indirect_X,
   Indirect_Y,
   NoneAddressing,
}

pub struct Cpu {
    pub status: Status,
    pub program_counter: u16,
    pub stack_pointer: u8,
    pub accumulator: u8,
    pub x_index: u8,
    pub y_index: u8,
    memory: Box<[u8]>,
}

type Address = u16;

impl Cpu {
    const PROGRAM_START: Address = 0xFFFC;

    pub fn new() -> Cpu {
        Cpu {
            status: Status::default(),
            program_counter: 0,
            stack_pointer: 0,
            accumulator: 0,
            x_index: 0,
            y_index: 0,
            memory: Box::new([0; 0xFFFF]),
        }
    }

    fn mem_read(&self, addr: Address) -> u8 {
        self.memory[addr as usize]
    }

    fn mem_write(&mut self, addr: Address, data: u8) {
        self.memory[addr as usize] = data;
    }

    fn mem_read_u16(&self, addr: Address) -> u16 {
        u16::from_le_bytes([self.mem_read(addr), self.mem_read(addr + 1)])
    }

    fn mem_write_u16(&mut self, addr: Address, data: u16) {
        let bytes = data.to_le_bytes();
        self.mem_write(addr, bytes[0]);
        self.mem_write(addr + 1, bytes[1]);
    }

    fn read_program(&mut self) -> u8 {
        let byte = self.mem_read(self.program_counter);
        self.program_counter += 1;
        byte
    }

    fn read_program_u16(&mut self) -> u16 {
        let val = self.mem_read_u16(self.program_counter);
        self.program_counter += 2;
        val
    }

    fn get_operand_address(&mut self, mode: AddressingMode) -> (Address, bool) {
        match mode {
            AddressingMode::Immediate => (self.program_counter, false),
            AddressingMode::ZeroPage => (self.read_program() as u16, false),
            AddressingMode::ZeroPage_X => (self.read_program().wrapping_add(self.x_index) as u16, false),
            AddressingMode::ZeroPage_Y => (self.read_program().wrapping_add(self.y_index) as u16, false),
            AddressingMode::Absolute => (self.read_program_u16(), false),
            AddressingMode::Absolute_X => {
                let base = self.read_program_u16();
                let addr = base.wrapping_add(self.x_index as u16);
                ((addr), (base & 0xFF00) != (addr & 0xFF00))
            },
            AddressingMode::Absolute_Y => {
                let base = self.read_program_u16();
                let addr = base.wrapping_add(self.y_index as u16);
                (addr, (base & 0xFF00) != (addr & 0xFF00))
            },
            AddressingMode::Indirect_X => {
                let zero_page_addr = self.read_program().wrapping_add(self.x_index) as u16;
                (self.mem_read_u16(zero_page_addr), false)
            },
            AddressingMode::Indirect_Y => {
                let zero_page_addr = self.read_program() as u16;
                let base = self.mem_read_u16(zero_page_addr);
                let addr = base.wrapping_add(self.y_index as u16);
                (addr, (base & 0xFF00) != (addr & 0xFF00))
            },
            AddressingMode::NoneAddressing => panic!("No addressing mode"),
        }
    }

    fn load_accumulator(&mut self, param: u8) {
        self.accumulator = param;
        self.update_status_flags(self.accumulator);
    }

    fn transfer_accumulator_to_x(&mut self) {
        self.x_index = self.accumulator;
        self.update_status_flags(self.x_index);
    }
    
    fn increment_x_index(&mut self) {
        self.x_index = self.x_index.wrapping_add(1);
        self.update_status_flags(self.x_index);
    }

    fn update_status_flags(&mut self, value: u8) {
        self.status.set(Status::Zero, value == 0);
        self.status.set(Status::Negative, value & 0b1000_0000 != 0);
    }

    fn reset(&mut self) {
        self.status = Status::default();
        self.stack_pointer = 0;
        self.accumulator = 0;
        self.x_index = 0;
        self.y_index = 0;

        self.program_counter = self.mem_read_u16(Self::PROGRAM_START);
    }

    fn load_at(&mut self, program: Vec<u8>, addr: Address) {
        self.memory[addr as usize..addr as usize + program.len()].copy_from_slice(&program);
        self.mem_write_u16(Self::PROGRAM_START, addr);
    }

    fn load(&mut self, program: Vec<u8>) {
        self.load_at(program, 0x8000);
    }

    pub fn run(&mut self) {
        loop {
            let opcode_value = self.read_program();
            if opcode_value == 0x00 {
                break;
            }
            let opcode = OPCODES_MAP.get(&opcode_value).unwrap();
            // match opcode {
            //     0xA9 => {
            //         let param = self.read_program();
            //         self.load_accumulator(param);
            //     }
            //     0xAA => self.transfer_accumulator_to_x(),
            //     0xE8 => self.increment_x_index(),
            //     _ => panic!("Unknown opcode: {:#X}", opcode),
            // }
        }
    }

    pub fn load_and_run(&mut self, program: Vec<u8>) {
        self.load(program);
        self.reset();
        self.run();
    }

    // TODO:
    // - opcodes table
    // - dispatch table (unary/binary -> operation -> fn)
}

#[cfg(test)]
mod test {
    use super::*;

    fn run_program(program: Vec<u8>) -> Cpu {
        let mut cpu = Cpu::new();
        cpu.load_and_run(program);
        cpu
    }

    #[test]
    fn test_load_accumulator() {
        let cpu = run_program(vec![0xA9, 0x42, 0x00]); // LDA #$42, BRK
        assert_eq!(cpu.accumulator, 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_transfer_accumulator_to_x() {
        let cpu = run_program(vec![0xA9, 0x42, 0xAA, 0x00]); // LDA #$42, TAX, BRK
        assert_eq!(cpu.x_index, 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_increment_x_index() {
        let cpu = run_program(vec![0xA9, 0xFF, 0xAA, 0xE8, 0x00]); // LDA #$FF, TAX, INX, BRK
        assert_eq!(cpu.x_index, 0x00);
        assert!(cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }
}
