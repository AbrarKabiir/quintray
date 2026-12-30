//! Puts a macro into a Word file, so that a test can see whether it runs. The macro only writes an
//! empty file. Nothing like it is kept in the repository, because virus scanners dislike such files.
//!
//! The format is described by Microsoft in MS-OVBA (the macros) and MS-CFB (the file around them).

const FREE: u32 = u32::MAX;
const END: u32 = u32::MAX - 1;
const FAT: u32 = u32::MAX - 2;

/// The part `word/vbaProject.bin`. `code` stands behind the document itself, where Word looks for
/// `Document_Open`.
pub fn vba_project(code: &str) -> Vec<u8> {
    let module = |name: &str, lines: &str| {
        packed(format!("Attribute VB_Name = \"{name}\"\r\n{lines}").as_bytes())
    };
    let document = "Attribute VB_Base = \"1Normal.ThisDocument\"\r\n\
        Attribute VB_GlobalNameSpace = False\r\nAttribute VB_Creatable = False\r\n\
        Attribute VB_PredeclaredId = True\r\nAttribute VB_Exposed = True\r\n\
        Attribute VB_TemplateDerived = True\r\nAttribute VB_Customizable = True\r\n";
    let document = &format!("{document}{code}");
    let id = "{917DED54-440B-4FD1-A5C1-74ACF261E600}";
    let project = format!(
        "ID=\"{id}\"\r\nDocument=ThisDocument/&H00000000\r\nName=\"Project\"\r\n\
         HelpContextID=\"0\"\r\nVersionCompatible32=\"393222000\"\r\nCMG=\"{}\"\r\nDPB=\"{}\"\r\n\
         GC=\"{}\"\r\n\r\n[Host Extender Info]\r\n\
         &H00000001={{3832D640-CF90-11CF-8E43-00A0C911005A}};VBE;&H00000000\r\n",
        hidden(id, &[0; 4]),
        hidden(id, &[0]),
        hidden(id, &[0xff]),
    );
    compound(
        ("PROJECT", project.into_bytes()),
        "VBA",
        vec![
            // In the order of the format: short names first.
            ("dir", packed(&directory())),
            ("ThisDocument", module("ThisDocument", document)),
            ("_VBA_PROJECT", vec![0xcc, 0x61, 0xff, 0xff, 0, 0, 0]),
        ],
    )
}

fn record(to: &mut Vec<u8>, id: u16, data: &[u8]) {
    to.extend(id.to_le_bytes());
    to.extend((data.len() as u32).to_le_bytes());
    to.extend(data);
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// What is in the project.
fn directory() -> Vec<u8> {
    let mut d = Vec::new();
    record(&mut d, 0x01, &1_u32.to_le_bytes());
    record(&mut d, 0x02, &0x409_u32.to_le_bytes());
    record(&mut d, 0x14, &0x409_u32.to_le_bytes());
    record(&mut d, 0x03, &1252_u16.to_le_bytes());
    record(&mut d, 0x04, b"Project");
    for id in [0x05, 0x40, 0x06, 0x3d] {
        record(&mut d, id, b"");
    }
    record(&mut d, 0x07, &[0; 4]);
    record(&mut d, 0x08, &[0; 4]);
    d.extend(9_u16.to_le_bytes());
    d.extend(4_u32.to_le_bytes());
    d.extend(1_u32.to_le_bytes());
    d.extend(1_u16.to_le_bytes());
    record(&mut d, 0x0c, b"");
    record(&mut d, 0x3c, b"");
    record(&mut d, 0x16, b"stdole");
    record(&mut d, 0x3e, &wide("stdole"));
    let library: &[u8] = b"*\\G{00020430-0000-0000-C000-000000000046}#2.0#0#C:\\Windows\\System32\\stdole2.tlb#OLE Automation";
    let mut reference = (library.len() as u32).to_le_bytes().to_vec();
    reference.extend(library);
    reference.extend([0; 6]);
    record(&mut d, 0x0d, &reference);
    record(&mut d, 0x0f, &1_u16.to_le_bytes());
    record(&mut d, 0x13, &0xffff_u16.to_le_bytes());
    let name = "ThisDocument";
    record(&mut d, 0x19, name.as_bytes());
    record(&mut d, 0x47, &wide(name));
    record(&mut d, 0x1a, name.as_bytes());
    record(&mut d, 0x32, &wide(name));
    record(&mut d, 0x1c, b"");
    record(&mut d, 0x48, b"");
    record(&mut d, 0x31, &[0; 4]);
    record(&mut d, 0x1e, &[0; 4]);
    record(&mut d, 0x2c, &0xffff_u16.to_le_bytes());
    record(&mut d, 0x22, b"");
    record(&mut d, 0x2b, b"");
    record(&mut d, 0x10, b"");
    d
}

/// The packing of MS-OVBA, without really making anything smaller.
fn packed(bytes: &[u8]) -> Vec<u8> {
    assert!(bytes.len() < 3600, "one piece is enough here");
    let mut piece = Vec::new();
    for eight in bytes.chunks(8) {
        piece.push(0);
        piece.extend(eight);
    }
    let head = 0xb000 | (piece.len() + 2 - 3) as u16;
    [&[1], &head.to_le_bytes()[..], &piece].concat()
}

/// Three values are lightly scrambled with the name of the project.
fn hidden(id: &str, data: &[u8]) -> String {
    let seed = 0x06_u8;
    let key = id.bytes().fold(0_u8, u8::wrapping_add);
    let mut out = vec![seed, seed ^ 2, seed ^ key];
    let (mut plain, mut one, mut two) = (key, seed ^ key, seed ^ 2);
    let ignored = usize::from((seed & 6) / 2);
    let length = (data.len() as u32).to_le_bytes();
    for byte in [&vec![7; ignored][..], &length, data].concat() {
        let next = byte ^ two.wrapping_add(plain);
        (two, one, plain) = (one, next, byte);
        out.push(next);
    }
    out.iter().map(|byte| format!("{byte:02X}")).collect()
}

/// A small file system in a file: one stream, and one folder with streams. All of them are small, so
/// they lie together in the "mini stream" in blocks of 64 bytes.
fn compound(stream: (&str, Vec<u8>), folder: &str, inside: Vec<(&str, Vec<u8>)>) -> Vec<u8> {
    let (mut small, mut small_chain) = (Vec::new(), Vec::new());
    let mut place = |bytes: &[u8]| {
        let first = small_chain.len() as u32;
        let blocks = bytes.len().div_ceil(64) as u32;
        small_chain.extend((1..blocks).map(|i| first + i));
        small_chain.push(END);
        small.extend(bytes);
        small.resize(small_chain.len() * 64, 0);
        first
    };
    // Number 0 is the root, 1 the folder, 2 the stream beside it.
    let mut entries = Vec::new();
    let first = place(&stream.1);
    entries.push(entry(folder, 1, (FREE, 2, 3), 0, 0));
    entries.push(entry(
        stream.0,
        2,
        (FREE, FREE, FREE),
        first,
        stream.1.len(),
    ));
    let last = inside.len() - 1;
    for (i, (name, bytes)) in inside.iter().enumerate() {
        let next = if i == last { FREE } else { 4 + i as u32 };
        let first = place(bytes);
        entries.push(entry(name, 2, (FREE, next, FREE), first, bytes.len()));
    }

    let blocks = |bytes: usize| bytes.div_ceil(512) as u32;
    let mut mini: Vec<u8> = small_chain
        .iter()
        .flat_map(|n: &u32| n.to_le_bytes())
        .collect();
    mini.resize(blocks(mini.len()) as usize * 512, 0xff);
    let directory = blocks((entries.len() + 1) * 128);
    let (mini_at, small_at) = (1 + directory, 1 + directory + blocks(mini.len()));
    entries.insert(
        0,
        entry("Root Entry", 5, (FREE, FREE, 1), small_at, small.len()),
    );

    let mut chain = vec![FAT];
    for length in [directory, blocks(mini.len()), blocks(small.len())] {
        let first = chain.len() as u32;
        chain.extend((1..length).map(|i| first + i));
        chain.push(END);
    }
    chain.resize(128, FREE);

    let mut file = vec![0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
    file.extend([0; 16]);
    for number in [0x3e_u16, 3, 0xfffe, 9, 6, 0, 0, 0, 0, 0] {
        file.extend(number.to_le_bytes());
    }
    let numbers = [1, 1, 0, 4096, mini_at, blocks(mini.len()), END, 0, 0];
    for number in numbers.into_iter().chain([FREE; 108]) {
        file.extend(number.to_le_bytes());
    }
    let add = |file: &mut Vec<u8>, bytes: &[u8], fill: u8| {
        file.extend(bytes);
        file.resize(file.len().next_multiple_of(512), fill);
    };
    add(
        &mut file,
        &chain
            .iter()
            .flat_map(|n| n.to_le_bytes())
            .collect::<Vec<_>>(),
        0xff,
    );
    add(&mut file, &entries.concat(), 0);
    add(&mut file, &mini, 0xff);
    add(&mut file, &small, 0);
    file
}

fn entry(name: &str, kind: u8, near: (u32, u32, u32), first: u32, size: usize) -> Vec<u8> {
    let mut e = wide(name);
    let length = e.len() as u16 + 2;
    e.resize(64, 0);
    e.extend(length.to_le_bytes());
    // 1: black. The names form a tree, and a tree of black entries is a plain list.
    e.extend([kind, 1]);
    for number in [near.0, near.1, near.2] {
        e.extend(number.to_le_bytes());
    }
    e.resize(116, 0);
    e.extend(first.to_le_bytes());
    e.extend((size as u64).to_le_bytes());
    e
}
