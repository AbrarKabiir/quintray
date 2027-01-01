//! Cutting a network into parts. One address is one number with 32 bits here, and only its text has
//! points.

use std::net::Ipv4Addr;

use super::{Dice, Exercise, Topic};
use crate::study::cards::Typed;

const ADDRESS: &str = "An address, such as 192.168.1.0.";
const SUBNET: &str = "An address with its prefix, such as 192.168.1.0/24.";
const PLACES: [&str; 4] = ["first", "second", "third", "last"];

/// A subnet in which the address of a host was given.
struct Net {
    host: u32,
    prefix: u32,
}

impl Net {
    /// Private addresses only, because the others belong to somebody.
    fn any(dice: &mut Dice) -> Net {
        let host = match dice.from(0, 2) {
            0 => 10 << 24 | dice.from(0, 0xff_ffff),
            1 => 172 << 24 | dice.from(16, 31) << 16 | dice.from(0, 0xffff),
            _ => 192 << 24 | 168 << 16 | dice.from(0, 0xffff),
        };
        // Small ones come most often. At /24 there is nothing to work out.
        let prefix = match dice.from(0, 3) {
            0 => dice.from(17, 23),
            _ => dice.from(25, 30),
        };
        Net { host, prefix }
    }

    /// So many bits are left for the hosts.
    fn left(&self) -> u32 {
        32 - self.prefix
    }

    fn first(&self) -> u32 {
        self.host >> self.left() << self.left()
    }

    fn last(&self) -> u32 {
        self.first() + ((1 << self.left()) - 1)
    }

    /// Which of the four numbers the border goes through, the size of a block in it, and the block.
    fn block(&self) -> (usize, u32, u32) {
        let place = (self.prefix / 8) as usize;
        let size = 1 << (8 - self.prefix % 8);
        let number = self.host >> (24 - 8 * place) & 255;
        (place, size, number / size * size)
    }

    /// The two steps that come first in almost every question.
    fn begin(&self) -> Vec<String> {
        let (place, size, from) = self.block();
        let number = self.host >> (24 - 8 * place) & 255;
        let bits = self.prefix % 8;
        let which = PLACES[place];
        vec![
            format!(
                "/{} takes {bits} bits of the {which} number, so the blocks there have a size of {size}.",
                self.prefix
            ),
            format!(
                "{number} falls into the block from {from} to {}.",
                from + size - 1
            ),
        ]
    }
}

fn text(address: u32) -> String {
    Ipv4Addr::from_bits(address).to_string()
}

pub(super) fn exercise(dice: &mut Dice) -> Exercise {
    let net = Net::any(dice);
    let (host, prefix) = (text(net.host), net.prefix);
    let (question, form, answer, typed, working) = match dice.from(0, 9) {
        0..=2 => {
            let answer = format!("{}/{prefix}", text(net.first()));
            let mut working = net.begin();
            working.push(format!("Behind it, everything is 0: {answer}."));
            (
                format!("A host has the address {host}/{prefix}. Which subnet is it in?"),
                SUBNET,
                answer,
                Typed::Text,
                working,
            )
        }
        3 => {
            let answer = text(net.last());
            let mut working = net.begin();
            working.push(format!(
                "The broadcast address is the last one of the subnet: {answer}."
            ));
            (
                format!("What is the broadcast address of the subnet with {host}/{prefix}?"),
                ADDRESS,
                answer,
                Typed::Text,
                working,
            )
        }
        4 => {
            let (is_first, end) = if dice.from(0, 1) == 0 {
                (true, "first")
            } else {
                (false, "last")
            };
            let mut working = net.begin();
            let answer = if is_first {
                working.push(format!("The subnet itself is {}.", text(net.first())));
                text(net.first() + 1)
            } else {
                working.push(format!("The broadcast address is {}.", text(net.last())));
                text(net.last() - 1)
            };
            let side = if is_first { "after" } else { "before" };
            working.push(format!("The {end} host is the one {side} it: {answer}."));
            (
                format!("What is the {end} address for a host in the subnet with {host}/{prefix}?"),
                ADDRESS,
                answer,
                Typed::Text,
                working,
            )
        }
        5 => {
            let left = net.left();
            let all = 1_u32 << left;
            let answer = (all - 2).to_string();
            (
                format!("How many hosts can a /{prefix} subnet have?"),
                "A number.",
                answer,
                Typed::Number,
                vec![
                    format!("32 − {prefix} = {left}"),
                    format!("{left} bits are left for the hosts, and 2^{left} is {all}."),
                    format!(
                        "The subnet itself and the broadcast address are no hosts: {all} − 2 = {}",
                        all - 2
                    ),
                ],
            )
        }
        6 => mask(prefix),
        7 => cut(dice, &net),
        8 => together(dice, &net),
        _ => {
            let hosts = dice.from(3, 1000);
            // The smallest power of two with room for two more.
            let left = 32 - (hosts + 1).leading_zeros();
            let (all, half) = (1 << left, 1 << (left - 1));
            (
                format!("Which prefix has the smallest subnet with room for {hosts} hosts?"),
                "The number behind the slash.",
                (32 - left).to_string(),
                Typed::Number,
                vec![
                    format!(
                        "With the subnet itself and the broadcast address: {hosts} + 2 = {}",
                        hosts + 2
                    ),
                    format!(
                        "{half} addresses are too few, and {all} are enough. {all} is 2^{left}."
                    ),
                    format!(
                        "{left} bits for the hosts leave 32 − {left} = {}",
                        32 - left
                    ),
                ],
            )
        }
    };
    Exercise {
        topic: Topic::Subnet,
        question,
        form: form.into(),
        answer,
        typed,
        working,
    }
}

type Parts = (String, &'static str, String, Typed, Vec<String>);

fn mask(prefix: u32) -> Parts {
    let answer = text(u32::MAX << (32 - prefix));
    let (whole, bits) = (prefix / 8, prefix % 8);
    let places: Vec<_> = (0..bits).map(|bit| (128_u32 >> bit).to_string()).collect();
    let sum: u32 = (0..bits).map(|bit| 128_u32 >> bit).sum();
    (
        format!("Write the subnet mask of /{prefix} with points."),
        "Four numbers, such as 255.255.255.0.",
        answer.clone(),
        Typed::Text,
        vec![
            format!("{whole} × 8 + {bits} = {prefix}"),
            format!("So {whole} numbers are 255, and the next one begins with {bits} ones."),
            format!("{} = {sum}", places.join(" + ")),
            format!("The mask is {answer}."),
        ],
    )
}

fn cut(dice: &mut Dice, net: &Net) -> Parts {
    let more = dice.from(1, 3);
    let count = 1_u32 << more;
    // Room for the new bits and for at least two hosts.
    let prefix = net.prefix.min(30 - more);
    let whole = Net {
        host: net.host,
        prefix,
    };
    let new = prefix + more;
    let which = dice.from(2, count);
    let size = 1_u32 << (32 - new);
    let answer = format!("{}/{new}", text(whole.first() + (which - 1) * size));
    let order = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth",
    ];
    let name = order[which as usize - 1];
    let begin = text(whole.first());
    (
        format!(
            "You cut {begin}/{prefix} into {count} subnets of the same size. What is the {name} one?"
        ),
        SUBNET,
        answer.clone(),
        Typed::Text,
        vec![
            format!("{count} parts need {more} more bits: {prefix} + {more} = {new}"),
            format!("Each /{new} has {size} addresses."),
            format!(
                "The {name} one begins {} × {size} addresses after {begin}: {answer}.",
                which - 1
            ),
        ],
    )
}

fn together(dice: &mut Dice, net: &Net) -> Parts {
    // Near enough that nobody sees the answer at once.
    let size = 1_u32 << net.left();
    let near = dice.from(1, size);
    let up = dice.from(0, 1) == 1;
    let other = if up { net.host + near } else { net.host - near };
    // At the edge of the private addresses it could leave them.
    let other = if other >> 16 == net.host >> 16 {
        other
    } else {
        net.host ^ 1
    };
    let there = Net {
        host: other,
        prefix: net.prefix,
    };
    let is_same = net.first() == there.first();
    let answer = if is_same { "yes" } else { "no" };
    let (host, other, prefix) = (text(net.host), text(other), net.prefix);
    (
        format!("Are {host} and {other} in the same /{prefix} subnet?"),
        "Yes or no.",
        answer.into(),
        Typed::Text,
        vec![
            format!("{host} is in {}/{prefix}.", text(net.first())),
            format!("{other} is in {}/{prefix}.", text(there.first())),
            format!("So the answer is {answer}."),
        ],
    )
}
