/// Una instrucción escrita para personas.
pub struct Instruction {
    pub text: String,
    /// Bytes que ocupa.
    pub length: u16,
}

const REGISTERS: [&str; 8] = ["B", "C", "D", "E", "H", "L", "(HL)", "A"];
const PAIRS: [&str; 4] = ["BC", "DE", "HL", "SP"];
const STACK_PAIRS: [&str; 4] = ["BC", "DE", "HL", "AF"];
const CONDITIONS: [&str; 4] = ["NZ", "Z", "NC", "C"];
const POINTERS: [&str; 4] = ["(BC)", "(DE)", "(HL+)", "(HL-)"];
const ARITHMETIC: [&str; 8] = [
    "ADD A,", "ADC A,", "SUB ", "SBC A,", "AND ", "XOR ", "OR ", "CP ",
];
const SHIFTS: [&str; 8] = ["RLC", "RRC", "RL", "RR", "SLA", "SRA", "SWAP", "SRL"];
const ACCUMULATOR: [&str; 8] = ["RLCA", "RRCA", "RLA", "RRA", "DAA", "CPL", "SCF", "CCF"];

/// Traduce la instrucción que hay en `address`. Los códigos que no existen salen como `DB`.
pub fn disassemble(read: impl Fn(u16) -> u8, address: u16) -> Instruction {
    let opcode = read(address);
    let byte = read(address.wrapping_add(1));
    let word = u16::from_le_bytes([byte, read(address.wrapping_add(2))]);
    // Los saltos cortos se cuentan desde la instrucción siguiente.
    let target = address
        .wrapping_add(2)
        .wrapping_add_signed((byte as i8).into());

    // Los códigos siguen un patrón: dos bits, tres bits y tres bits.
    let y = usize::from(opcode >> 3 & 7);
    let z = usize::from(opcode & 7);
    let pair = y >> 1;
    let (text, length) = match opcode {
        0x00 => ("NOP".into(), 1),
        0x08 => (format!("LD (${word:04X}),SP"), 3),
        0x10 => ("STOP".into(), 2),
        0x18 => (format!("JR ${target:04X}"), 2),
        0x20 | 0x28 | 0x30 | 0x38 => (format!("JR {},${target:04X}", CONDITIONS[y - 4]), 2),
        0x76 => ("HALT".into(), 1),
        _ if opcode < 0x40 => match z {
            1 if y & 1 == 0 => (format!("LD {},${word:04X}", PAIRS[pair]), 3),
            1 => (format!("ADD HL,{}", PAIRS[pair]), 1),
            2 if y & 1 == 0 => (format!("LD {},A", POINTERS[pair]), 1),
            2 => (format!("LD A,{}", POINTERS[pair]), 1),
            3 if y & 1 == 0 => (format!("INC {}", PAIRS[pair]), 1),
            3 => (format!("DEC {}", PAIRS[pair]), 1),
            4 => (format!("INC {}", REGISTERS[y]), 1),
            5 => (format!("DEC {}", REGISTERS[y]), 1),
            6 => (format!("LD {},${byte:02X}", REGISTERS[y]), 2),
            _ => (ACCUMULATOR[y].into(), 1),
        },
        _ if opcode < 0x80 => (format!("LD {},{}", REGISTERS[y], REGISTERS[z]), 1),
        0x80..=0xBF => (format!("{}{}", ARITHMETIC[y], REGISTERS[z]), 1),
        0xCB => (extended(byte), 2),
        0xC0 | 0xC8 | 0xD0 | 0xD8 => (format!("RET {}", CONDITIONS[y]), 1),
        0xC2 | 0xCA | 0xD2 | 0xDA => (format!("JP {},${word:04X}", CONDITIONS[y]), 3),
        0xC4 | 0xCC | 0xD4 | 0xDC => (format!("CALL {},${word:04X}", CONDITIONS[y]), 3),
        0xC1 | 0xD1 | 0xE1 | 0xF1 => (format!("POP {}", STACK_PAIRS[pair]), 1),
        0xC5 | 0xD5 | 0xE5 | 0xF5 => (format!("PUSH {}", STACK_PAIRS[pair]), 1),
        0xC3 => (format!("JP ${word:04X}"), 3),
        0xC9 => ("RET".into(), 1),
        0xCD => (format!("CALL ${word:04X}"), 3),
        0xD9 => ("RETI".into(), 1),
        0xE0 => (format!("LDH ($FF{byte:02X}),A"), 2),
        0xF0 => (format!("LDH A,($FF{byte:02X})"), 2),
        0xE2 => ("LDH (C),A".into(), 1),
        0xF2 => ("LDH A,(C)".into(), 1),
        0xE8 => (format!("ADD SP,{}", byte as i8), 2),
        0xF8 => (format!("LD HL,SP{:+}", byte as i8), 2),
        0xE9 => ("JP HL".into(), 1),
        0xF9 => ("LD SP,HL".into(), 1),
        0xEA => (format!("LD (${word:04X}),A"), 3),
        0xFA => (format!("LD A,(${word:04X})"), 3),
        0xF3 => ("DI".into(), 1),
        0xFB => ("EI".into(), 1),
        _ if z == 6 => (format!("{}${byte:02X}", ARITHMETIC[y]), 2),
        _ if z == 7 => (format!("RST ${:02X}", opcode & 0x38), 1),
        _ => (format!("DB ${opcode:02X}"), 1),
    };
    Instruction { text, length }
}

/// Las que empiezan por CB: giros y bits sueltos.
fn extended(opcode: u8) -> String {
    let y = usize::from(opcode >> 3 & 7);
    let register = REGISTERS[usize::from(opcode & 7)];
    match opcode >> 6 {
        0 => format!("{} {register}", SHIFTS[y]),
        1 => format!("BIT {y},{register}"),
        2 => format!("RES {y},{register}"),
        _ => format!("SET {y},{register}"),
    }
}
