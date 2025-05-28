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

#[derive(Clone, Copy)]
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

#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(non_camel_case_types)]
pub enum AddressingMode {
   Immediate,
   ZeroPage,
   ZeroPage_X,
   ZeroPage_Y,
   Absolute,
   Absolute_X,
   Absolute_Y,
   Indirect,
   Indirect_X,
   Indirect_Y,
   Accumulator,
   Relative,
   Implied,
}

#[derive(Debug, PartialEq)]
pub enum PageCrossed {
    No,
    Yes,
}

pub enum InstructionType {
    NoOperand,
    U8Operand,
    Jump,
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

    #[must_use]
    fn mem_read(&self, addr: Address) -> u8 {
        self.memory[addr as usize]
    }

    fn mem_write(&mut self, addr: Address, data: u8) {
        self.memory[addr as usize] = data;
    }

    #[must_use]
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

    #[must_use]
    fn get_operand_address(&mut self, mode: AddressingMode) -> (Address, PageCrossed) {
        let page_crossed = |base: u16, addr: u16| {
            if (base & 0xFF00) != (addr & 0xFF00) {
                PageCrossed::Yes
            } else {
                PageCrossed::No
            }
        };
        match mode {
            AddressingMode::Immediate => {
                let addr = self.program_counter;
                self.program_counter += 1;
                (addr, PageCrossed::No)
            },
            AddressingMode::ZeroPage => (self.read_program() as u16, PageCrossed::No),
            AddressingMode::ZeroPage_X => (self.read_program().wrapping_add(self.x_index) as u16, PageCrossed::No),
            AddressingMode::ZeroPage_Y => (self.read_program().wrapping_add(self.y_index) as u16, PageCrossed::No),
            AddressingMode::Absolute => (self.read_program_u16(), PageCrossed::No),
            AddressingMode::Absolute_X => {
                let base = self.read_program_u16();
                let addr = base.wrapping_add(self.x_index as u16);
                ((addr), page_crossed(base, addr))
            },
            AddressingMode::Absolute_Y => {
                let base = self.read_program_u16();
                let addr = base.wrapping_add(self.y_index as u16);
                (addr, page_crossed(base, addr))
            },
            AddressingMode::Indirect => {
                let base = self.read_program_u16();
                let addr = self.mem_read_u16(base);
                (addr, PageCrossed::No)
            },
            AddressingMode::Indirect_X => {
                let zero_page_addr = self.read_program().wrapping_add(self.x_index) as u16;
                (self.mem_read_u16(zero_page_addr), PageCrossed::No)
            },
            AddressingMode::Indirect_Y => {
                let zero_page_addr = self.read_program() as u16;
                let base = self.mem_read_u16(zero_page_addr);
                let addr = base.wrapping_add(self.y_index as u16);
                (addr, page_crossed(base, addr))
            },
            AddressingMode::Relative => {
                let offset = self.read_program() as i8;
                let addr = self.program_counter.wrapping_add(offset as u16);
                (addr, PageCrossed::No)
            },
            AddressingMode::Implied | AddressingMode::Accumulator => panic!("No addressing mode"),
        }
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
        // +2 because we read the next instruction
        // -1 because we increment the program counter after reading the instruction
        self.stack_push_u16(self.program_counter + 2 - 1); 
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

    fn execute_implied(&mut self, instruction: Instruction) {
        match instruction {
            Instruction::TAX => self.transfer_accumulator_to_x(),
            Instruction::TAY => self.transfer_accumulator_to_y(),
            Instruction::TSX => self.transfer_stack_pointer_to_x(),
            Instruction::TXA => self.transfer_x_to_accumulator(),
            Instruction::TXS => self.transfer_x_to_stack_pointer(),
            Instruction::TYA => self.transfer_y_to_accumulator(),
            Instruction::INX => self.increment_x_index(),
            Instruction::INY => self.increment_y_index(),
            Instruction::DEX => self.decrement_x_index(),
            Instruction::DEY => self.decrement_y_index(),
            Instruction::CLC => self.clear_carry_flag(),
            Instruction::CLD => self.clear_decimal_mode(),
            Instruction::CLI => self.clear_interrupt_disable(),
            Instruction::CLV => self.clear_overflow_flag(),
            Instruction::SEC => self.set_carry_flag(),
            Instruction::SED => self.set_decimal_mode(),
            Instruction::SEI => self.set_interrupt_disable(),
            Instruction::NOP => self.no_operation(),
            Instruction::BRK => self.force_interrupt(),
            Instruction::RTI => self.return_from_interrupt(),
            Instruction::RTS => self.return_from_subroutine(),
            Instruction::PHA => self.push_accumulator(),
            Instruction::PHP => self.push_processor_status(),
            Instruction::PLA => self.pull_accumulator(),
            Instruction::PLP => self.pull_processor_status(),
            _ => panic!("Invalid implied instruction"),
        }
    }

    fn get_u8_instruction(&mut self, instruction: Instruction) -> fn(&mut Self, u8) {
        match instruction {
            Instruction::LDA => Self::load_accumulator,
            Instruction::LDX => Self::load_x_index,
            Instruction::LDY => Self::load_y_index,
            Instruction::ADC => Self::add_with_carry,
            Instruction::SBC => Self::subtract_with_carry,
            Instruction::AND => Self::logical_and,
            Instruction::EOR => Self::exclusive_or,
            Instruction::ORA => Self::logical_inclusive_or,
            Instruction::ASL => Self::arithmetic_shift_left,
            Instruction::LSR => Self::logical_shift_right,
            Instruction::ROL => Self::rotate_left,
            Instruction::ROR => Self::rotate_right,
            Instruction::CMP => Self::compare,
            Instruction::CPX => Self::compare_x,
            Instruction::CPY => Self::compare_y,
            Instruction::BIT => Self::bit_test,
            Instruction::DEC => Self::decrement_memory,
            Instruction::INC => Self::increment_memory,
            Instruction::STA => Self::store_accumulator,
            Instruction::STX => Self::store_x_index,
            Instruction::STY => Self::store_y_index,
            Instruction::BCC => Self::branch_if_carry_clear,
            Instruction::BCS => Self::branch_if_carry_set,
            Instruction::BEQ => Self::branch_if_equal,
            Instruction::BMI => Self::branch_if_minus,
            Instruction::BNE => Self::branch_if_not_equal,
            Instruction::BPL => Self::branch_if_positive,
            Instruction::BVC => Self::branch_if_overflow_clear,
            Instruction::BVS => Self::branch_if_overflow_set,
            _ => panic!("Invalid u8 instruction"),
        }
    }

    fn execute_u8(&mut self, instruction: Instruction, param: u8) {
        let instruction_fn = self.get_u8_instruction(instruction);
        instruction_fn(self, param);
    }

    fn execute_jump(&mut self, instruction: Instruction, param: u16) {
        match instruction {
            Instruction::JMP => self.jump(param),
            Instruction::JSR => self.jump_to_subroutine(param),
            _ => panic!("Invalid u16 instruction"),
        }
    }

    pub fn run(&mut self) {
        loop {
            let opcode_value = self.read_program();
            if opcode_value == 0x00 {
                break;
            }

            let opcode = OPCODES_MAP.get(&opcode_value).unwrap();
            match opcode.instruction_type {
                InstructionType::NoOperand => {
                    self.execute_implied(opcode.instruction)
                },
                InstructionType::U8Operand => {
                    if opcode.addressing_mode == AddressingMode::Accumulator {
                        self.execute_u8(opcode.instruction, self.accumulator);
                    }
                    let (addr, _) = self.get_operand_address(opcode.addressing_mode);
                    let param = self.mem_read(addr);
                    self.execute_u8(opcode.instruction, param)
                },
                InstructionType::Jump => {
                    let (addr, _) = self.get_operand_address(opcode.addressing_mode);
                    self.execute_jump(opcode.instruction, addr)
                },
            }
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
    fn test_page_cross_detected() {
        let mut cpu = Cpu::new();
        cpu.x_index = 0xFF;
        cpu.program_counter = 0x1000;
        cpu.mem_write_u16(0x1000, 0x80FF); // Base address

        let (addr, crossed) = cpu.get_operand_address(AddressingMode::Absolute_X);
        assert_eq!(addr, 0x81FE);
        assert_eq!(crossed, PageCrossed::Yes);
    }

    fn run_program(mut program: Vec<u8>) -> Cpu {
        program.push(0); // BRK
        let mut cpu = Cpu::new();
        cpu.load_and_run(program);
        cpu
    }

    #[test]
    fn test_load_accumulator() {
        let value = 0x42;
        let cpu = run_program(vec![0xA9, value]); // LDA value
        assert_eq!(cpu.accumulator, value);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_transfer_accumulator_to_x() {
        let value = 0x42;
        let cpu = run_program(vec![0xA9, value, 0xAA]); // LDA value, TAX
        assert_eq!(cpu.x_index, value);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_increment_x_index() {
        let cpu = run_program(vec![0xA9, 0xFF, 0xAA, 0xE8]); // LDA #$FF, TAX, INX
        assert_eq!(cpu.x_index, 0x00);
        assert!(cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_add_with_carry_to_zero_sets_no_flags() {
        let value = 0x42;
        let cpu = run_program(vec![0x69, value]); // ADC value
        assert_eq!(cpu.accumulator, value);
        assert!(!cpu.status.contains(Status::Carry));
        assert!(!cpu.status.contains(Status::Overflow));
    }

    #[test]
    fn test_add_with_carry_adds_carry() {
        let value = 0x42;
        let cpu = run_program(vec![0x38, 0x69, value]); // SEC, ADC value
        assert_eq!(cpu.accumulator, value + 1);
        assert!(!cpu.status.contains(Status::Carry));
        assert!(!cpu.status.contains(Status::Overflow));
    }

    #[test]
    fn test_add_with_carry_sets_carry_flag() {
        let cpu = run_program(vec![0xA9, 0xFF, 0x69, 1]); // LDA #$FF, ADC #$1
        assert_eq!(cpu.accumulator, 0);
        assert!(cpu.status.contains(Status::Carry));
        assert!(!cpu.status.contains(Status::Overflow));
    }

    #[test]
    fn test_add_with_carry_sets_overflow_flag() {
        let cpu = run_program(vec![0xA9, 0x7F, 0x69, 2]); // LDA #$7F, ADC #$2
        assert_eq!(cpu.accumulator, 0x81);
        assert!(!cpu.status.contains(Status::Carry));
        assert!(cpu.status.contains(Status::Overflow));
    }
}
