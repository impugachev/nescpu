use bitflags::bitflags;
use crate::opcodes::OPCODES_MAP;

bitflags! {
    pub struct Status: u8 {
        const Carry            = 1 << 0;
        const Zero             = 1 << 1;
        const InterruptDisable = 1 << 2;
        const Decimal          = 1 << 3;
        const Break            = 1 << 4;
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
    const STACK: Address = 0x0100;
    const STACK_RESET: u8 = 0xfd;

    pub fn new() -> Cpu {
        Cpu {
            status: Status::default(),
            program_counter: 0,
            stack_pointer: Self::STACK_RESET,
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

    fn stack_pop(&mut self) -> u8 {
        self.stack_pointer = self.stack_pointer.wrapping_add(1);
        self.mem_read(Self::STACK + self.stack_pointer as u16)
    }

    fn stack_push(&mut self, data: u8) {
        self.mem_write(Self::STACK + self.stack_pointer as u16, data);
        self.stack_pointer = self.stack_pointer.wrapping_sub(1)
    }

    fn stack_push_u16(&mut self, data: u16) {
        let bytes = data.to_le_bytes();
        self.stack_push(bytes[1]);
        self.stack_push(bytes[0]);
    }

    fn stack_pop_u16(&mut self) -> u16 {
        let low = self.stack_pop();
        let high = self.stack_pop();
        u16::from_le_bytes([low, high])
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

    // Instructions

    fn add_with_carry(&mut self, param: u8) {
        let sum = self.accumulator as u16
            + param as u16
            + self.status.contains(Status::Carry) as u16;

        let carry = sum > u8::MAX as u16;
        self.status.set(Status::Carry, carry);

        let result = sum as u8;
        self.status.set(Status::Overflow, 
            (param ^ result) & (result ^ self.accumulator) & 0b1000_0000 != 0);

        self.load_accumulator(result);
    }
    fn subtract_with_carry(&mut self, param: u8) {
        self.add_with_carry(((param as i8).wrapping_neg().wrapping_sub(1)) as u8);
    }

    fn logical_and(&mut self, param: u8) {
        self.load_accumulator(self.accumulator & param);
    }
    fn exclusive_or(&mut self, param: u8) {
        self.load_accumulator(self.accumulator ^ param);
    }
    fn logical_inclusive_or(&mut self, param: u8) {
        self.load_accumulator(self.accumulator | param);
    }

    fn arithmetic_shift_left(&mut self, param: u8) {
        let result = param << 1;
        self.status.set(Status::Carry, param & 0b1000_0000 != 0);
        self.load_accumulator(result);
    }
    fn logical_shift_right(&mut self, param: u8) {
        self.status.set(Status::Carry, param & 0b0000_0001 != 0);
        self.load_accumulator(param >> 1);
    }

    fn rotate_left(&mut self, param: u8) {
        let carry = param & 0b1000_0000 != 0;
        let result = (param << 1) | (self.status.contains(Status::Carry) as u8);
        self.status.set(Status::Carry, carry);
        self.load_accumulator(result);
    }
    fn rotate_right(&mut self, param: u8) {
        let carry = param & 0b0000_0001 != 0;
        let result = (param >> 1) | (self.status.contains(Status::Carry) as u8) << 7;
        self.status.set(Status::Carry, carry);
        self.load_accumulator(result);
    }

    fn branch_if_carry_set(&mut self, param: u8) {
        self.branch(Status::Carry, true, param);
    }
    fn branch_if_carry_clear(&mut self, param: u8) {
        self.branch(Status::Carry, false, param);
    }
    fn branch_if_equal(&mut self, param: u8) {
        self.branch(Status::Zero, true, param);
    }
    fn branch_if_not_equal(&mut self, param: u8) {
        self.branch(Status::Zero, false, param);
    }
    fn branch_if_minus(&mut self, param: u8) {
        self.branch(Status::Negative, true, param);
    }
    fn branch_if_positive(&mut self, param: u8) {
        self.branch(Status::Negative, false, param);
    }
    fn branch_if_overflow_set(&mut self, param: u8) {
        self.branch(Status::Overflow, true, param);
    }
    fn branch_if_overflow_clear(&mut self, param: u8) {
        self.branch(Status::Overflow, false, param);
    }
    fn branch(&mut self, flag: Status, expected: bool, param: u8) {
        if self.status.contains(flag) == expected {
            self.program_counter = self.program_counter.wrapping_add(param as u16);
        }
    }

    fn bit_test(&mut self, param: u8) {
        let result = self.accumulator & param;
        self.status.set(Status::Overflow, (param & 0b0100_0000) != 0);
        self.update_status_flags(result);
    }

    fn force_interrupt(&mut self) {
        // self.stack_push_u16(self.program_counter);
        // self.stack_push(self.status.bits());
        // self.status.set(Status::Break, true);
        panic!("BRK not implemented");
    }

    fn clear_carry_flag(&mut self) {
        self.status.set(Status::Carry, false);
    }
    fn clear_decimal_mode(&mut self) {
        self.status.set(Status::Decimal, false);
    }
    fn clear_interrupt_disable(&mut self) {
        self.status.set(Status::InterruptDisable, false);
    }
    fn clear_overflow_flag(&mut self) {
        self.status.set(Status::Overflow, false);
    }
    fn set_carry_flag(&mut self) {
        self.status.set(Status::Carry, true);
    }
    fn set_decimal_mode(&mut self) {
        self.status.set(Status::Decimal, true);
    }
    fn set_interrupt_disable(&mut self) {
        self.status.set(Status::InterruptDisable, true);
    }

    fn compare(&mut self, param: u8) {
        self.compare_impl(self.accumulator, param);
    }
    fn compare_x(&mut self, param: u8) {
        self.compare_impl(self.x_index, param);
    }
    fn compare_y(&mut self, param: u8) {
        self.compare_impl(self.y_index, param);
    }
    fn compare_impl(&mut self, register: u8, param: u8) {
        self.status.set(Status::Carry, register >= param);
        self.update_status_flags(register.wrapping_sub(param));
    }

    fn decrement_memory(&mut self, param: u8) {
        self.update_status_flags(param.wrapping_sub(1));
    }
    fn decrement_x_index(&mut self) {
        self.load_x_index(self.x_index.wrapping_sub(1));
    }
    fn decrement_y_index(&mut self) {
        self.load_y_index(self.y_index.wrapping_sub(1));
    }

    fn increment_memory(&mut self, param: u8) {
        self.update_status_flags(param.wrapping_add(1));
    }
    fn increment_x_index(&mut self) {
        self.load_x_index(self.x_index.wrapping_add(1));
    }
    fn increment_y_index(&mut self) {
        self.load_y_index(self.y_index.wrapping_add(1));
    }

    fn jump(&mut self, param: u16) {
        self.program_counter = param;
    }
    fn jump_to_subroutine(&mut self, param: u16) {
        self.stack_push_u16(self.program_counter + 2 - 1); // but why?
        self.program_counter = param;
    }

    fn load_accumulator(&mut self, param: u8) {
        self.accumulator = param;
        self.update_status_flags(self.accumulator);
    }
    fn load_x_index(&mut self, param: u8) {
        self.x_index = param;
        self.update_status_flags(self.x_index);
    }
    fn load_y_index(&mut self, param: u8) {
        self.y_index = param;
        self.update_status_flags(self.y_index);
    }

    fn no_operation(&mut self) {}

    fn push_accumulator(&mut self) {
        self.stack_push(self.accumulator);
    }
    fn push_processor_status(&mut self) {
        self.stack_push(self.status.bits());
    }
    fn pull_accumulator(&mut self) {
        let accumulator = self.stack_pop();
        self.load_accumulator(accumulator);
    }
    fn pull_processor_status(&mut self) {
        self.status = Status::from_bits_truncate(self.stack_pop());
    }

    fn return_from_interrupt(&mut self) {
        self.pull_processor_status();
        self.program_counter = self.stack_pop_u16();
    }
    fn return_from_subroutine(&mut self) {
        self.program_counter = self.stack_pop_u16() + 1;
    }
    
    fn store_accumulator(&mut self, param: u8) {
        self.mem_write(param as u16, self.accumulator);
    }
    fn store_x_index(&mut self, param: u8) {
        self.mem_write(param as u16, self.x_index);
    }
    fn store_y_index(&mut self, param: u8) {
        self.mem_write(param as u16, self.y_index);
    }

    fn transfer_accumulator_to_x(&mut self) {
        self.x_index = self.accumulator;
        self.update_status_flags(self.x_index);
    }
    fn transfer_accumulator_to_y(&mut self) {
        self.y_index = self.accumulator;
        self.update_status_flags(self.y_index);
    }
    fn transfer_stack_pointer_to_x(&mut self) {
        self.x_index = self.stack_pointer;
        self.update_status_flags(self.x_index);
    }
    fn transfer_x_to_accumulator(&mut self) {
        self.accumulator = self.x_index;
        self.update_status_flags(self.accumulator);
    }
    fn transfer_x_to_stack_pointer(&mut self) {
        self.stack_pointer = self.x_index;
    }
    fn transfer_y_to_accumulator(&mut self) {
        self.accumulator = self.y_index;
        self.update_status_flags(self.accumulator);
    }

    fn update_status_flags(&mut self, value: u8) {
        self.status.set(Status::Zero, value == 0);
        self.status.set(Status::Negative, value & 0b1000_0000 != 0);
    }

    fn reset(&mut self) {
        self.status = Status::default();
        self.stack_pointer = Self::STACK_RESET;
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
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_stack_operations() {
        let mut cpu = Cpu::new();
        cpu.stack_push(0x42);
        cpu.stack_push(0x43);
        assert_eq!(cpu.stack_pop(), 0x43);
        assert_eq!(cpu.stack_pop(), 0x42);

        cpu.stack_push_u16(0x4243);
        assert_eq!(cpu.stack_pop_u16(), 0x4243);
    }

    #[test]
    fn test_addressing_modes() {
        let mut cpu = Cpu::new();
        cpu.x_index = 1;
        cpu.y_index = 2;
        cpu.program_counter = 0x1000;
        cpu.mem_write(0x1000, 0x42); // Immediate value
        cpu.mem_write(0x0042, 0x43); // Zero page value
        cpu.mem_write(0x0043, 0x44); // Zero page + X value
        cpu.mem_write(0x0044, 0x45); // Zero page + Y value

        let (addr, crossed) = cpu.get_operand_address(AddressingMode::Immediate);
        assert_eq!(addr, 0x1000);
        assert!(!crossed);

        let (addr, crossed) = cpu.get_operand_address(AddressingMode::ZeroPage);
        assert_eq!(addr, 0x42);
        assert!(!crossed);

        let (addr, crossed) = cpu.get_operand_address(AddressingMode::ZeroPage_X);
        assert_eq!(addr, 0x43);
        assert!(!crossed);

        let (addr, crossed) = cpu.get_operand_address(AddressingMode::ZeroPage_Y);
        assert_eq!(addr, 0x44);
        assert!(!crossed);
    }

    #[test]
    fn test_page_cross_detected() {
        let mut cpu = Cpu::new();
        cpu.x_index = 0xFF;
        cpu.program_counter = 0x1000;
        cpu.mem_write_u16(0x1000, 0x80FF); // Base address

        let (addr, crossed) = cpu.get_operand_address(AddressingMode::Absolute_X);
        assert_eq!(addr, 0x81FE);
        assert!(crossed);
    }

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

    #[test]
    fn test_arithmetic_operations() {
        let cpu = run_program(vec![
            0xA9, 0x50,     // LDA #$50
            0x69, 0x50,     // ADC #$50
            0xE9, 0x40,     // SBC #$40
            0x00,           // BRK
        ]);
        assert_eq!(cpu.accumulator, 0x60);
        assert!(cpu.status.contains(Status::Carry));
    }

    #[test]
    fn test_logical_operations() {
        let cpu = run_program(vec![
            0xA9, 0xFF,     // LDA #$FF
            0x29, 0x0F,     // AND #$0F
            0x49, 0x05,     // EOR #$05
            0x09, 0x70,     // ORA #$70
            0x00,           // BRK
        ]);
        assert_eq!(cpu.accumulator, 0x7A);
    }

    #[test]
    fn test_shifts_and_rotates() {
        let cpu = run_program(vec![
            0xA9, 0x81,     // LDA #$81
            0x0A,           // ASL A
            0x6A,           // ROR A
            0x2A,           // ROL A
            0x4A,           // LSR A
            0x00,           // BRK
        ]);
        assert_eq!(cpu.accumulator, 0x40);
        assert!(!cpu.status.contains(Status::Carry));
    }

    #[test]
    fn test_branch_instructions() {
        let cpu = run_program(vec![
            0xA9, 0x00,     // LDA #$00
            0xF0, 0x02,     // BEQ +2
            0xA9, 0x42,     // LDA #$42
            0x00,           // BRK
        ]);
        assert_eq!(cpu.accumulator, 0x00);

        let cpu = run_program(vec![
            0xA9, 0x42,     // LDA #$42
            0xF0, 0x02,     // BEQ +2
            0xA9, 0x00,     // LDA #$00
            0x00,           // BRK
        ]);
        assert_eq!(cpu.accumulator, 0x00);
    }

    #[test]
    fn test_status_flags() {
        let cpu = run_program(vec![
            0x38,           // SEC
            0xF8,           // SED
            0x78,           // SEI
            0x18,           // CLC
            0xD8,           // CLD
            0x58,           // CLI
            0xB8,           // CLV
            0x00,           // BRK
        ]);
        assert!(!cpu.status.contains(Status::Carry));
        assert!(!cpu.status.contains(Status::Decimal));
        assert!(!cpu.status.contains(Status::InterruptDisable));
        assert!(!cpu.status.contains(Status::Overflow));
    }

    #[test]
    fn test_comparison_operations() {
        let cpu = run_program(vec![
            0xA9, 0x40,     // LDA #$40
            0xA2, 0x40,     // LDX #$40
            0xA0, 0x40,     // LDY #$40
            0xC9, 0x40,     // CMP #$40
            0xE0, 0x40,     // CPX #$40
            0xC0, 0x40,     // CPY #$40
            0x00,           // BRK
        ]);
        assert!(cpu.status.contains(Status::Zero));
        assert!(cpu.status.contains(Status::Carry));
    }

    #[test]
    fn test_transfers() {
        let cpu = run_program(vec![
            0xA9, 0x42,     // LDA #$42
            0xAA,           // TAX
            0xA8,           // TAY
            0x8A,           // TXA
            0x98,           // TYA
            0xBA,           // TSX
            0x9A,           // TXS
            0x00,           // BRK
        ]);
        assert_eq!(cpu.accumulator, 0x42);
        assert_eq!(cpu.x_index, 0x42);
        assert_eq!(cpu.y_index, 0x42);
    }

    #[test]
    fn test_increments_and_decrements() {
        let cpu = run_program(vec![
            0xA2, 0x01,     // LDX #$01
            0xA0, 0xFF,     // LDY #$FF
            0xE8,           // INX
            0xC8,           // INY
            0xCA,           // DEX
            0x88,           // DEY
            0x00,           // BRK
        ]);
        assert_eq!(cpu.x_index, 0x01);
        assert_eq!(cpu.y_index, 0x00);
        assert!(cpu.status.contains(Status::Zero));
    }
}
