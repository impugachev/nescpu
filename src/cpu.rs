use bitflags::bitflags;
use crate::opcodes::OPCODES_MAP;

bitflags! {
    #[derive(Debug, PartialEq)]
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
    Store,
    MemoryModify,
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
            self.program_counter = self.program_counter.wrapping_add(param as i8 as u16);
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

    fn decrement_memory(&mut self, param: u8) -> u8 {
        let result = param.wrapping_sub(1);
        self.update_status_flags(result);
        result
    }
    fn decrement_x_index(&mut self) {
        self.load_x_index(self.x_index.wrapping_sub(1));
    }
    fn decrement_y_index(&mut self) {
        self.load_y_index(self.y_index.wrapping_sub(1));
    }

    fn increment_memory(&mut self, param: u8) -> u8 {
        let result = param.wrapping_add(1);
        self.update_status_flags(result);
        result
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

    fn get_memory_modify_instruction(&mut self, instruction: Instruction) -> fn(&mut Self, u8) -> u8 {
        match instruction {
            Instruction::DEC => Self::decrement_memory,
            Instruction::INC => Self::increment_memory,
            _ => panic!("Invalid memory modify instruction"),
        }
    }

    fn execute_u8(&mut self, instruction: Instruction, param: u8) {
        let instruction_fn = self.get_u8_instruction(instruction);
        instruction_fn(self, param);
    }

    fn execute_memory_modify(&mut self, instruction: Instruction, addr: u16) {
        let param = self.mem_read(addr);
        let instruction_fn = self.get_memory_modify_instruction(instruction);
        let result = instruction_fn(self, param);
        self.mem_write(addr, result);
    }

    fn execute_store(&mut self, instruction: Instruction, addr: u16) {
        let data = match instruction {
            Instruction::STA => self.accumulator,
            Instruction::STX => self.x_index,
            Instruction::STY => self.y_index,
            _ => panic!("Invalid store instruction"),
        };
        self.mem_write(addr, data)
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
                    if opcode.addressing_mode == AddressingMode::Accumulator {
                        self.execute_u8(opcode.instruction, self.accumulator);
                    } else {
                        self.execute_implied(opcode.instruction)
                    }
                },
                InstructionType::U8Operand => {
                    let (addr, _) = self.get_operand_address(opcode.addressing_mode);
                    let param = self.mem_read(addr);
                    self.execute_u8(opcode.instruction, param);
                },
                InstructionType::Store => {
                    let (addr, _) = self.get_operand_address(opcode.addressing_mode);
                    self.execute_store(opcode.instruction, addr);
                },
                InstructionType::Jump => {
                    let (addr, _) = self.get_operand_address(opcode.addressing_mode);
                    self.execute_jump(opcode.instruction, addr)
                },
                InstructionType::MemoryModify => {
                    let (addr, _) = self.get_operand_address(opcode.addressing_mode);
                    self.execute_memory_modify(opcode.instruction, addr);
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

    #[test]
    fn test_mem_read_write() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x1234, 0x42);
        assert_eq!(cpu.mem_read(0x1234), 0x42);
    }

    #[test]
    fn test_mem_read_write_u16() {
        let mut cpu = Cpu::new();
        cpu.mem_write_u16(0x1234, 0x4321);
        assert_eq!(cpu.mem_read_u16(0x1234), 0x4321);
        assert_eq!(cpu.mem_read(0x1234), 0x21); // Little endian low byte
        assert_eq!(cpu.mem_read(0x1235), 0x43); // Little endian high byte
    }

    #[test]
    fn test_stack_push_pop() {
        let mut cpu = Cpu::new();
        let initial_sp = cpu.stack_pointer;
        cpu.stack_push(0x42);
        assert_eq!(cpu.stack_pointer, initial_sp.wrapping_sub(1));
        let value = cpu.stack_pop();
        assert_eq!(value, 0x42);
        assert_eq!(cpu.stack_pointer, initial_sp);
    }

    #[test]
    fn test_stack_push_pop_u16() {
        let mut cpu = Cpu::new();
        let initial_sp = cpu.stack_pointer;
        cpu.stack_push_u16(0x1234);
        assert_eq!(cpu.stack_pointer, initial_sp.wrapping_sub(2));
        let value = cpu.stack_pop_u16();
        assert_eq!(value, 0x1234);
        assert_eq!(cpu.stack_pointer, initial_sp);
    }

    #[test]
    fn test_load_x_index() {
        let value = 0x42;
        let cpu = run_program(vec![0xA2, value]); // LDX value
        assert_eq!(cpu.x_index, value);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_load_y_index() {
        let value = 0x42;
        let cpu = run_program(vec![0xA0, value]); // LDY value
        assert_eq!(cpu.y_index, value);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_load_zero_sets_zero_flag() {
        let cpu = run_program(vec![0xA9, 0x00]); // LDA #$00
        assert_eq!(cpu.accumulator, 0x00);
        assert!(cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_load_negative_sets_negative_flag() {
        let cpu = run_program(vec![0xA9, 0x80]); // LDA #$80
        assert_eq!(cpu.accumulator, 0x80);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_logical_and() {
        let cpu = run_program(vec![0xA9, 0xFF, 0x29, 0x0F]); // LDA #$FF, AND #$0F
        assert_eq!(cpu.accumulator, 0x0F);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_logical_and_zero() {
        let cpu = run_program(vec![0xA9, 0xFF, 0x29, 0x00]); // LDA #$FF, AND #$00
        assert_eq!(cpu.accumulator, 0x00);
        assert!(cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_exclusive_or() {
        let cpu = run_program(vec![0xA9, 0xFF, 0x49, 0x0F]); // LDA #$FF, EOR #$0F
        assert_eq!(cpu.accumulator, 0xF0);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_logical_inclusive_or() {
        let cpu = run_program(vec![0xA9, 0x0F, 0x09, 0xF0]); // LDA #$0F, ORA #$F0
        assert_eq!(cpu.accumulator, 0xFF);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_compare_equal() {
        let cpu = run_program(vec![0xA9, 0x42, 0xC9, 0x42]); // LDA #$42, CMP #$42
        assert!(cpu.status.contains(Status::Carry));
        assert!(cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_compare_greater() {
        let cpu = run_program(vec![0xA9, 0x43, 0xC9, 0x42]); // LDA #$43, CMP #$42
        assert!(cpu.status.contains(Status::Carry));
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_compare_less() {
        let cpu = run_program(vec![0xA9, 0x41, 0xC9, 0x42]); // LDA #$41, CMP #$42
        assert!(!cpu.status.contains(Status::Carry));
        assert!(!cpu.status.contains(Status::Zero));
        assert!(cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_compare_x() {
        let cpu = run_program(vec![0xA2, 0x42, 0xE0, 0x42]); // LDX #$42, CPX #$42
        assert!(cpu.status.contains(Status::Carry));
        assert!(cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_compare_y() {
        let cpu = run_program(vec![0xA0, 0x42, 0xC0, 0x42]); // LDY #$42, CPY #$42
        assert!(cpu.status.contains(Status::Carry));
        assert!(cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_transfer_accumulator_to_y() {
        let value = 0x42;
        let cpu = run_program(vec![0xA9, value, 0xA8]); // LDA value, TAY
        assert_eq!(cpu.y_index, value);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_transfer_x_to_accumulator() {
        let value = 0x42;
        let cpu = run_program(vec![0xA2, value, 0x8A]); // LDX value, TXA
        assert_eq!(cpu.accumulator, value);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_transfer_y_to_accumulator() {
        let value = 0x42;
        let cpu = run_program(vec![0xA0, value, 0x98]); // LDY value, TYA
        assert_eq!(cpu.accumulator, value);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_transfer_x_to_stack_pointer() {
        let value = 0x42;
        let cpu = run_program(vec![0xA2, value, 0x9A]); // LDX value, TXS
        assert_eq!(cpu.stack_pointer, value);
    }

    #[test]
    fn test_transfer_stack_pointer_to_x() {
        let cpu = run_program(vec![0xBA]); // TSX
        assert_eq!(cpu.x_index, Cpu::STACK_RESET); // Should copy initial stack pointer
        assert!(!cpu.status.contains(Status::Zero));
        assert!(cpu.status.contains(Status::Negative)); // 0xFD has bit 7 set
    }

    #[test]
    fn test_increment_y_index() {
        let cpu = run_program(vec![0xA0, 0x41, 0xC8]); // LDY #$41, INY
        assert_eq!(cpu.y_index, 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_increment_y_overflow() {
        let cpu = run_program(vec![0xA0, 0xFF, 0xC8]); // LDY #$FF, INY
        assert_eq!(cpu.y_index, 0x00);
        assert!(cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_decrement_x_index() {
        let cpu = run_program(vec![0xA2, 0x43, 0xCA]); // LDX #$43, DEX
        assert_eq!(cpu.x_index, 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_decrement_y_index() {
        let cpu = run_program(vec![0xA0, 0x43, 0x88]); // LDY #$43, DEY
        assert_eq!(cpu.y_index, 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_decrement_underflow() {
        let cpu = run_program(vec![0xA2, 0x00, 0xCA]); // LDX #$00, DEX
        assert_eq!(cpu.x_index, 0xFF);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_clear_carry_flag() {
        let cpu = run_program(vec![0x38, 0x18]); // SEC, CLC
        assert!(!cpu.status.contains(Status::Carry));
    }

    #[test]
    fn test_set_carry_flag() {
        let cpu = run_program(vec![0x38]); // SEC
        assert!(cpu.status.contains(Status::Carry));
    }

    #[test]
    fn test_clear_decimal_mode() {
        let cpu = run_program(vec![0xF8, 0xD8]); // SED, CLD
        assert!(!cpu.status.contains(Status::Decimal));
    }

    #[test]
    fn test_set_decimal_mode() {
        let cpu = run_program(vec![0xF8]); // SED
        assert!(cpu.status.contains(Status::Decimal));
    }

    #[test]
    fn test_clear_interrupt_disable() {
        let cpu = run_program(vec![0x78, 0x58]); // SEI, CLI
        assert!(!cpu.status.contains(Status::InterruptDisable));
    }

    #[test]
    fn test_set_interrupt_disable() {
        let cpu = run_program(vec![0x78]); // SEI
        assert!(cpu.status.contains(Status::InterruptDisable));
    }

    #[test]
    fn test_clear_overflow_flag() {
        let mut cpu = Cpu::new();
        cpu.status.set(Status::Overflow, true);
        let cpu = run_program(vec![0xB8]); // CLV
        assert!(!cpu.status.contains(Status::Overflow));
    }

    #[test]
    fn test_push_pull_accumulator() {
        let cpu = run_program(vec![0xA9, 0x42, 0x48, 0xA9, 0x00, 0x68]); // LDA #$42, PHA, LDA #$00, PLA
        assert_eq!(cpu.accumulator, 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_push_pull_processor_status() {
        let cpu = run_program(vec![0x38, 0x08, 0x18, 0x28]); // SEC, PHP, CLC, PLP
        assert!(cpu.status.contains(Status::Carry));
    }

    #[test]
    fn test_subtract_with_carry() {
        let cpu = run_program(vec![0xA9, 0x50, 0x38, 0xE9, 0x30]); // LDA #$50, SEC, SBC #$30
        assert_eq!(cpu.accumulator, 0x20);
        assert!(cpu.status.contains(Status::Carry));
        assert!(!cpu.status.contains(Status::Overflow));
    }

    #[test]
    fn test_subtract_with_borrow() {
        let cpu = run_program(vec![0xA9, 0x30, 0x18, 0xE9, 0x50]); // LDA #$30, CLC, SBC #$50
        assert_eq!(cpu.accumulator, 0xDF); // 30 - 50 - 1 = -33 = 0xDF
        assert!(!cpu.status.contains(Status::Carry));
        assert!(!cpu.status.contains(Status::Overflow));
    }

    #[test]
    fn test_no_operation() {
        let cpu = run_program(vec![0xA9, 0x42, 0xEA, 0xEA]); // LDA #$42, NOP, NOP
        assert_eq!(cpu.accumulator, 0x42);
    }

    #[test]
    fn test_zero_page_addressing() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x80, 0x42);
        cpu.load_and_run(vec![0xA5, 0x80, 0x00]); // LDA $80, BRK
        assert_eq!(cpu.accumulator, 0x42);
    }

    #[test]
    fn test_zero_page_x_addressing() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x85, 0x42);
        cpu.load_and_run(vec![0xA2, 0x05, 0xB5, 0x80, 0x00]); // LDX #$05, LDA $80,X, BRK
        assert_eq!(cpu.accumulator, 0x42);
    }

    #[test]
    fn test_reset_function() {
        let mut cpu = Cpu::new();
        cpu.accumulator = 0x42;
        cpu.x_index = 0x43;
        cpu.y_index = 0x44;
        cpu.status.set(Status::Carry, true);
        cpu.mem_write_u16(Cpu::PROGRAM_START, 0x1234);

        cpu.reset();

        assert_eq!(cpu.accumulator, 0);
        assert_eq!(cpu.x_index, 0);
        assert_eq!(cpu.y_index, 0);
        assert_eq!(cpu.stack_pointer, Cpu::STACK_RESET);
        assert_eq!(cpu.status, Status::default());
        assert_eq!(cpu.program_counter, 0x1234);
    }

    #[test]
    fn test_load_at_function() {
        let mut cpu = Cpu::new();
        let program = vec![0xA9, 0x42, 0x00]; // LDA #$42, BRK
        cpu.load_at(program.clone(), 0x1000);

        assert_eq!(cpu.mem_read(0x1000), 0xA9);
        assert_eq!(cpu.mem_read(0x1001), 0x42);
        assert_eq!(cpu.mem_read(0x1002), 0x00);
        assert_eq!(cpu.mem_read_u16(Cpu::PROGRAM_START), 0x1000);
    }

    #[test]
    fn test_transfer_zero_sets_zero_flag() {
        let cpu = run_program(vec![0xA9, 0x00, 0xAA]); // LDA #$00, TAX
        assert_eq!(cpu.x_index, 0x00);
        assert!(cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_transfer_negative_sets_negative_flag() {
        let cpu = run_program(vec![0xA9, 0x80, 0xA8]); // LDA #$80, TAY
        assert_eq!(cpu.y_index, 0x80);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_program_counter_advancement() {
        let mut cpu = Cpu::new();
        cpu.load(vec![0xA9, 0x42, 0xEA, 0x00]); // LDA #$42, NOP, BRK
        cpu.reset();
        let initial_pc = cpu.program_counter;

        // Execute LDA #$42 (2 bytes)
        cpu.read_program(); // Read opcode
        cpu.read_program(); // Read immediate value
        assert_eq!(cpu.program_counter, initial_pc + 2);
    }

    #[test]
    fn test_get_operand_address_immediate() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        let (addr, page_crossed) = cpu.get_operand_address(AddressingMode::Immediate);
        assert_eq!(addr, 0x1000);
        assert_eq!(page_crossed, PageCrossed::No);
        assert_eq!(cpu.program_counter, 0x1001); // Should advance
    }

    #[test]
    fn test_get_operand_address_zero_page() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        cpu.mem_write(0x1000, 0x80); // Zero page address
        let (addr, page_crossed) = cpu.get_operand_address(AddressingMode::ZeroPage);
        assert_eq!(addr, 0x0080);
        assert_eq!(page_crossed, PageCrossed::No);
        assert_eq!(cpu.program_counter, 0x1001); // Should advance
    }

    #[test]
    fn test_status_flags_default() {
        let cpu = Cpu::new();
        assert!(cpu.status.contains(Status::AlwaysOne));
        assert!(!cpu.status.contains(Status::Carry));
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
        assert!(!cpu.status.contains(Status::Overflow));
    }

    #[test]
    fn test_add_with_carry_edge_cases() {
        // Test 127 + 1 = 128 (overflow from positive to negative)
        let cpu = run_program(vec![0xA9, 0x7F, 0x69, 0x01]); // LDA #$7F, ADC #$01
        assert_eq!(cpu.accumulator, 0x80);
        assert!(!cpu.status.contains(Status::Carry));
        assert!(cpu.status.contains(Status::Overflow));
        assert!(cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_subtract_edge_cases() {
        // Test 128 - 1 = 127 (overflow from negative to positive)
        let cpu = run_program(vec![0xA9, 0x80, 0x38, 0xE9, 0x01]); // LDA #$80, SEC, SBC #$01
        assert_eq!(cpu.accumulator, 0x7F);
        assert!(cpu.status.contains(Status::Carry));
        assert!(cpu.status.contains(Status::Overflow));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_multiple_flag_operations() {
        let cpu = run_program(vec![
            0x38, // SEC - Set Carry
            0xF8, // SED - Set Decimal
            0x78, // SEI - Set Interrupt Disable
            0x18, // CLC - Clear Carry
        ]);
        assert!(!cpu.status.contains(Status::Carry)); // Should be cleared
        assert!(cpu.status.contains(Status::Decimal)); // Should still be set
        assert!(cpu.status.contains(Status::InterruptDisable)); // Should still be set
    }

    #[test]
    fn test_zero_page_y_addressing() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x85, 0x42);
        cpu.load_and_run(vec![0xA0, 0x05, 0xB6, 0x80, 0x00]); // LDY #$05, LDX $80,Y, BRK
        assert_eq!(cpu.x_index, 0x42);
    }

    #[test]
    fn test_get_operand_address_absolute() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        cpu.mem_write_u16(0x1000, 0x1234);
        let (addr, page_crossed) = cpu.get_operand_address(AddressingMode::Absolute);
        assert_eq!(addr, 0x1234);
        assert_eq!(page_crossed, PageCrossed::No);
        assert_eq!(cpu.program_counter, 0x1002);
    }

    #[test]
    fn test_get_operand_address_absolute_x() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        cpu.x_index = 0x05;
        cpu.mem_write_u16(0x1000, 0x1234);
        let (addr, page_crossed) = cpu.get_operand_address(AddressingMode::Absolute_X);
        assert_eq!(addr, 0x1239);
        assert_eq!(page_crossed, PageCrossed::No);
    }

    #[test]
    fn test_get_operand_address_absolute_y() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        cpu.y_index = 0x05;
        cpu.mem_write_u16(0x1000, 0x1234);
        let (addr, page_crossed) = cpu.get_operand_address(AddressingMode::Absolute_Y);
        assert_eq!(addr, 0x1239);
        assert_eq!(page_crossed, PageCrossed::No);
    }

    #[test]
    fn test_get_operand_address_zero_page_x() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        cpu.x_index = 0x05;
        cpu.mem_write(0x1000, 0x80);
        let (addr, page_crossed) = cpu.get_operand_address(AddressingMode::ZeroPage_X);
        assert_eq!(addr, 0x0085);
        assert_eq!(page_crossed, PageCrossed::No);
    }

    #[test]
    fn test_get_operand_address_zero_page_y() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        cpu.y_index = 0x05;
        cpu.mem_write(0x1000, 0x80);
        let (addr, page_crossed) = cpu.get_operand_address(AddressingMode::ZeroPage_Y);
        assert_eq!(addr, 0x0085);
        assert_eq!(page_crossed, PageCrossed::No);
    }

    #[test]
    fn test_get_operand_address_indirect() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        cpu.mem_write_u16(0x1000, 0x2000); // Pointer to indirect address
        cpu.mem_write_u16(0x2000, 0x3456); // Actual target address
        let (addr, page_crossed) = cpu.get_operand_address(AddressingMode::Indirect);
        assert_eq!(addr, 0x3456);
        assert_eq!(page_crossed, PageCrossed::No);
    }

    #[test]
    fn test_get_operand_address_indirect_x() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        cpu.x_index = 0x05;
        cpu.mem_write(0x1000, 0x80); // Zero page base
        cpu.mem_write_u16(0x85, 0x1234); // Target address at $80 + X
        let (addr, page_crossed) = cpu.get_operand_address(AddressingMode::Indirect_X);
        assert_eq!(addr, 0x1234);
        assert_eq!(page_crossed, PageCrossed::No);
    }

    #[test]
    fn test_get_operand_address_indirect_y() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        cpu.y_index = 0x05;
        cpu.mem_write(0x1000, 0x80); // Zero page base
        cpu.mem_write_u16(0x80, 0x1234); // Base address
        let (addr, page_crossed) = cpu.get_operand_address(AddressingMode::Indirect_Y);
        assert_eq!(addr, 0x1239); // Base + Y
        assert_eq!(page_crossed, PageCrossed::No);
    }

    #[test]
    fn test_get_operand_address_relative() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        cpu.mem_write(0x1000, 0x10); // +16 offset
        let (addr, page_crossed) = cpu.get_operand_address(AddressingMode::Relative);
        assert_eq!(addr, 0x1011); // 0x1001 (after reading) + 0x10
        assert_eq!(page_crossed, PageCrossed::No);
    }

    #[test]
    fn test_get_operand_address_relative_negative() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        cpu.mem_write(0x1000, 0xF0); // -16 offset
        let (addr, page_crossed) = cpu.get_operand_address(AddressingMode::Relative);
        assert_eq!(addr, 0x0FF1); // 0x1001 (after reading) + (-16)
        assert_eq!(page_crossed, PageCrossed::No);
    }

    #[test]
    fn test_jump_changes_program_counter() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x1234, 0x00); // Put BRK at jump target
        cpu.load_and_run(vec![0x4C, 0x34, 0x12]); // JMP $1234
        // After jump, we should be at the target address
        assert_eq!(cpu.program_counter, 0x1235); // 0x1234 + 1 after BRK
    }

    #[test]
    fn test_jump_to_subroutine_pushes_return_address() {
        let mut cpu = Cpu::new();
        let initial_sp = cpu.stack_pointer;

        // Set up: JSR pushes return address, then we manually check stack
        cpu.mem_write(0x1234, 0x00); // BRK at subroutine
        cpu.load_and_run(vec![0x20, 0x34, 0x12]); // JSR $1234

        // Stack should have been modified
        assert_eq!(cpu.stack_pointer, initial_sp - 2);
    }

    #[test]
    fn test_return_from_subroutine_restores_pc() {
        let mut cpu = Cpu::new();
        let initial_sp = cpu.stack_pointer;

        // Set up: push a return address and execute RTS
        cpu.stack_push_u16(0x1000);
        let program = vec![0x60]; // RTS only
        cpu.load(program);
        cpu.reset(); // This will pop our value from stack, so push again
        cpu.stack_push_u16(0x1000);
        cpu.run(); // Run RTS

        // Should return to pushed address + 1
        assert_eq!(cpu.program_counter, 0x1002); // 0x1000 + 1 + 1 (RTS adds 1)
        assert_eq!(cpu.stack_pointer, initial_sp); // Stack should be restored
    }

    #[test]
    fn test_bit_test_zero_page() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x80, 0x80); // Set bit 7
        cpu.load_and_run(vec![0xA9, 0x80, 0x24, 0x80, 0x00]); // LDA #$80, BIT $80, BRK

        assert!(!cpu.status.contains(Status::Zero)); // A & M = 0x80 & 0x80 = 0x80 (not zero)
        assert!(cpu.status.contains(Status::Negative)); // Bit 7 of memory is set
        assert!(!cpu.status.contains(Status::Overflow)); // Bit 6 of memory is clear
    }

    #[test]
    fn test_bit_test_overflow_flag() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x80, 0x40); // Set bit 6 (overflow)
        cpu.load_and_run(vec![0xA9, 0x40, 0x24, 0x80, 0x00]); // LDA #$40, BIT $80, BRK

        assert!(!cpu.status.contains(Status::Zero)); // A & M = 0x40 & 0x40 = 0x40 (not zero)
        assert!(!cpu.status.contains(Status::Negative)); // Bit 7 of memory is clear
        assert!(cpu.status.contains(Status::Overflow)); // Bit 6 of memory is set
    }

    #[test]
    fn test_load_function() {
        let mut cpu = Cpu::new();
        let program = vec![0xA9, 0x42, 0x00];
        cpu.load(program);

        // Program should be loaded at 0x8000
        assert_eq!(cpu.mem_read(0x8000), 0xA9);
        assert_eq!(cpu.mem_read(0x8001), 0x42);
        assert_eq!(cpu.mem_read(0x8002), 0x00);

        // Program start should point to 0x8000
        assert_eq!(cpu.mem_read_u16(Cpu::PROGRAM_START), 0x8000);
    }

    #[test]
    fn test_zero_page_wrapping() {
        let mut cpu = Cpu::new();
        cpu.x_index = 0x10;
        cpu.program_counter = 0x1000;
        cpu.mem_write(0x1000, 0xFF); // Zero page address that will wrap
        let (addr, _) = cpu.get_operand_address(AddressingMode::ZeroPage_X);
        assert_eq!(addr, 0x000F); // 0xFF + 0x10 = 0x10F, wrapped to 0x0F
    }

    #[test]
    fn test_branch_instructions_exist() {
        // Test that branch instructions are recognized and execute correctly

        // Test BCC with carry clear (should branch)
        let cpu = run_program(vec![0x18, 0x90, 0x00]); // CLC, BCC +0
        assert!(!cpu.status.contains(Status::Carry));

        // Test BCS with carry set (should branch)
        let cpu = run_program(vec![0x38, 0xB0, 0x00]); // SEC, BCS +0
        assert!(cpu.status.contains(Status::Carry));

        // Test BEQ with zero flag set (should branch)
        let cpu = run_program(vec![0xA9, 0x00, 0xF0, 0x00]); // LDA #$00, BEQ +0
        assert!(cpu.status.contains(Status::Zero));

        // Test BNE with zero flag clear (should branch)
        let cpu = run_program(vec![0xA9, 0x01, 0xD0, 0x00]); // LDA #$01, BNE +0
        assert!(!cpu.status.contains(Status::Zero));

        // Test BMI with negative flag set (should branch)
        let cpu = run_program(vec![0xA9, 0x80, 0x30, 0x00]); // LDA #$80, BMI +0
        assert!(cpu.status.contains(Status::Negative));

        // Test BPL with negative flag clear (should branch)
        let cpu = run_program(vec![0xA9, 0x7F, 0x10, 0x00]); // LDA #$7F, BPL +0
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_branch_overflow_flags() {
        // Test BVS with overflow set
        let cpu = run_program(vec![0xA9, 0x7F, 0x69, 0x01, 0x70, 0x00]); // LDA #$7F, ADC #$01, BVS +0
        assert!(cpu.status.contains(Status::Overflow));

        // Test BVC with overflow clear
        let cpu = run_program(vec![0xA9, 0x7F, 0x69, 0x00, 0x50, 0x00]); // LDA #$7F, ADC #$00, BVC +0
        assert!(!cpu.status.contains(Status::Overflow));
    }

    #[test]
    fn test_branch_condition_checking() {
        // Test that branches check the right conditions

        // BCC should not branch when carry is set
        let cpu = run_program(vec![0x38, 0x90, 0x00, 0xA9, 0xFF]); // SEC, BCC +0, LDA #$FF
        assert_eq!(cpu.accumulator, 0xFF); // LDA should execute

        // BCS should not branch when carry is clear
        let cpu = run_program(vec![0x18, 0xB0, 0x00, 0xA9, 0xFF]); // CLC, BCS +0, LDA #$FF
        assert_eq!(cpu.accumulator, 0xFF); // LDA should execute

        // BEQ should not branch when zero flag is clear
        let cpu = run_program(vec![0xA9, 0x01, 0xF0, 0x00, 0xA9, 0xFF]); // LDA #$01, BEQ +0, LDA #$FF
        assert_eq!(cpu.accumulator, 0xFF); // Second LDA should execute

        // BNE should not branch when zero flag is set
        let cpu = run_program(vec![0xA9, 0x00, 0xD0, 0x00, 0xA9, 0xFF]); // LDA #$00, BNE +0, LDA #$FF
        assert_eq!(cpu.accumulator, 0xFF); // Second LDA should execute
    }

    #[test]
    fn test_branch_relative_addressing() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        cpu.mem_write(0x1000, 0x10); // +16 offset
        let (addr, _) = cpu.get_operand_address(AddressingMode::Relative);
        assert_eq!(addr, 0x1011); // 0x1001 (after reading) + 0x10
    }

    #[test]
    fn test_branch_relative_addressing_negative() {
        let mut cpu = Cpu::new();
        cpu.program_counter = 0x1000;
        cpu.mem_write(0x1000, 0xF0); // -16 offset (0xF0 = -16 as signed)
        let (addr, _) = cpu.get_operand_address(AddressingMode::Relative);
        assert_eq!(addr, 0x0FF1); // 0x1001 (after reading) + (-16)
    }

    #[test]
    fn test_store_accumulator_zero_page() {
        let mut cpu = Cpu::new();
        cpu.load_and_run(vec![0xA9, 0x42, 0x85, 0x80, 0x00]); // LDA #$42, STA $80, BRK
        assert_eq!(cpu.mem_read(0x80), 0x42);
        assert_eq!(cpu.accumulator, 0x42);
    }

    #[test]
    fn test_store_x_zero_page() {
        let mut cpu = Cpu::new();
        cpu.load_and_run(vec![0xA2, 0x42, 0x86, 0x80, 0x00]); // LDX #$42, STX $80, BRK
        assert_eq!(cpu.mem_read(0x80), 0x42);
        assert_eq!(cpu.x_index, 0x42);
    }

    #[test]
    fn test_store_y_zero_page() {
        let mut cpu = Cpu::new();
        cpu.load_and_run(vec![0xA0, 0x42, 0x84, 0x80, 0x00]); // LDY #$42, STY $80, BRK
        assert_eq!(cpu.mem_read(0x80), 0x42);
        assert_eq!(cpu.y_index, 0x42);
    }

    #[test]
    fn test_store_accumulator_absolute() {
        let mut cpu = Cpu::new();
        cpu.load_and_run(vec![0xA9, 0x42, 0x8D, 0x34, 0x12, 0x00]); // LDA #$42, STA $1234, BRK
        assert_eq!(cpu.mem_read(0x1234), 0x42);
    }

    #[test]
    fn test_absolute_addressing_load() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x1234, 0x42);
        cpu.load_and_run(vec![0xAD, 0x34, 0x12, 0x00]); // LDA $1234, BRK
        assert_eq!(cpu.accumulator, 0x42);
    }

    #[test]
    fn test_absolute_x_addressing_load() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x1239, 0x42);
        cpu.load_and_run(vec![0xA2, 0x05, 0xBD, 0x34, 0x12, 0x00]); // LDX #$05, LDA $1234,X, BRK
        assert_eq!(cpu.accumulator, 0x42);
    }

    #[test]
    fn test_absolute_y_addressing_load() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x1239, 0x42);
        cpu.load_and_run(vec![0xA0, 0x05, 0xB9, 0x34, 0x12, 0x00]); // LDY #$05, LDA $1234,Y, BRK
        assert_eq!(cpu.accumulator, 0x42);
    }

    #[test]
    fn test_accumulator_addressing_asl() {
        let cpu = run_program(vec![0xA9, 0x40, 0x0A]); // LDA #$40, ASL A
        assert_eq!(cpu.accumulator, 0x80);
        assert!(!cpu.status.contains(Status::Carry));
        assert!(cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_accumulator_addressing_asl_with_carry() {
        let cpu = run_program(vec![0xA9, 0x80, 0x0A]); // LDA #$80, ASL A
        assert_eq!(cpu.accumulator, 0x00);
        assert!(cpu.status.contains(Status::Carry));
        assert!(cpu.status.contains(Status::Zero));
    }

    #[test]
    fn test_accumulator_addressing_lsr() {
        let cpu = run_program(vec![0xA9, 0x02, 0x4A]); // LDA #$02, LSR A
        assert_eq!(cpu.accumulator, 0x01);
        assert!(!cpu.status.contains(Status::Carry));
        assert!(!cpu.status.contains(Status::Zero));
    }

    #[test]
    fn test_accumulator_addressing_lsr_with_carry() {
        let cpu = run_program(vec![0xA9, 0x01, 0x4A]); // LDA #$01, LSR A
        assert_eq!(cpu.accumulator, 0x00);
        assert!(cpu.status.contains(Status::Carry));
        assert!(cpu.status.contains(Status::Zero));
    }

    #[test]
    fn test_accumulator_addressing_rol() {
        let cpu = run_program(vec![0xA9, 0x40, 0x2A]); // LDA #$40, ROL A
        assert_eq!(cpu.accumulator, 0x80);
        assert!(!cpu.status.contains(Status::Carry));
        assert!(cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_accumulator_addressing_rol_with_carry() {
        let cpu = run_program(vec![0x38, 0xA9, 0x40, 0x2A]); // SEC, LDA #$40, ROL A
        assert_eq!(cpu.accumulator, 0x81);
        assert!(!cpu.status.contains(Status::Carry));
        assert!(cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_accumulator_addressing_ror() {
        let cpu = run_program(vec![0xA9, 0x02, 0x6A]); // LDA #$02, ROR A
        assert_eq!(cpu.accumulator, 0x01);
        assert!(!cpu.status.contains(Status::Carry));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_accumulator_addressing_ror_with_carry() {
        let cpu = run_program(vec![0x38, 0xA9, 0x02, 0x6A]); // SEC, LDA #$02, ROR A
        assert_eq!(cpu.accumulator, 0x81);
        assert!(!cpu.status.contains(Status::Carry));
        assert!(cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_increment_memory_zero_page() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x80, 0x41);
        cpu.load_and_run(vec![0xE6, 0x80, 0x00]); // INC $80, BRK
        assert_eq!(cpu.mem_read(0x80), 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_increment_memory_zero_page_x() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x85, 0x41);
        cpu.load_and_run(vec![0xA2, 0x05, 0xF6, 0x80, 0x00]); // LDX #$05, INC $80,X, BRK
        assert_eq!(cpu.mem_read(0x85), 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_increment_memory_absolute() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x1234, 0x41);
        cpu.load_and_run(vec![0xEE, 0x34, 0x12, 0x00]); // INC $1234, BRK
        assert_eq!(cpu.mem_read(0x1234), 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_increment_memory_absolute_x() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x1239, 0x41);
        cpu.load_and_run(vec![0xA2, 0x05, 0xFE, 0x34, 0x12, 0x00]); // LDX #$05, INC $1234,X, BRK
        assert_eq!(cpu.mem_read(0x1239), 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_increment_memory_wraparound() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x80, 0xFF);
        cpu.load_and_run(vec![0xE6, 0x80, 0x00]); // INC $80, BRK
        assert_eq!(cpu.mem_read(0x80), 0x00);
        assert!(cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_increment_memory_sets_negative_flag() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x80, 0x7F);
        cpu.load_and_run(vec![0xE6, 0x80, 0x00]); // INC $80, BRK
        assert_eq!(cpu.mem_read(0x80), 0x80);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_decrement_memory_zero_page() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x80, 0x43);
        cpu.load_and_run(vec![0xC6, 0x80, 0x00]); // DEC $80, BRK
        assert_eq!(cpu.mem_read(0x80), 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_decrement_memory_zero_page_x() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x85, 0x43);
        cpu.load_and_run(vec![0xA2, 0x05, 0xD6, 0x80, 0x00]); // LDX #$05, DEC $80,X, BRK
        assert_eq!(cpu.mem_read(0x85), 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_decrement_memory_absolute() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x1234, 0x43);
        cpu.load_and_run(vec![0xCE, 0x34, 0x12, 0x00]); // DEC $1234, BRK
        assert_eq!(cpu.mem_read(0x1234), 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_decrement_memory_absolute_x() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x1239, 0x43);
        cpu.load_and_run(vec![0xA2, 0x05, 0xDE, 0x34, 0x12, 0x00]); // LDX #$05, DEC $1234,X, BRK
        assert_eq!(cpu.mem_read(0x1239), 0x42);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_decrement_memory_underflow() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x80, 0x00);
        cpu.load_and_run(vec![0xC6, 0x80, 0x00]); // DEC $80, BRK
        assert_eq!(cpu.mem_read(0x80), 0xFF);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_decrement_memory_sets_zero_flag() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x80, 0x01);
        cpu.load_and_run(vec![0xC6, 0x80, 0x00]); // DEC $80, BRK
        assert_eq!(cpu.mem_read(0x80), 0x00);
        assert!(cpu.status.contains(Status::Zero));
        assert!(!cpu.status.contains(Status::Negative));
    }

    #[test]
    fn test_decrement_memory_clears_negative_flag() {
        let mut cpu = Cpu::new();
        cpu.mem_write(0x80, 0x81);
        cpu.load_and_run(vec![0xC6, 0x80, 0x00]); // DEC $80, BRK
        assert_eq!(cpu.mem_read(0x80), 0x80);
        assert!(!cpu.status.contains(Status::Zero));
        assert!(cpu.status.contains(Status::Negative));
    }
}
