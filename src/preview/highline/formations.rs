//! Reinforcements for the scheduled service. Each row joins the three
//! lead slots at the same instant. Coordinates are map XY. Heights come
//! directly from the plan so a landing and a firing position always agree.
use super::*;

#[derive(Clone, Copy)]
pub(in crate::nightfall) struct Post {
    pub id: u8,
    pub at: [u16; 2],
    pub high: bool,
}
const fn floor(id: u8, x: u16, y: u16) -> Post {
    Post {
        id,
        at: [x, y],
        high: false,
    }
}
const fn upper(id: u8, x: u16, y: u16) -> Post {
    Post {
        high: true,
        ..floor(id, x, y)
    }
}

const POSTS: [[&[Post]; CREWS_PER_STATION]; 3] = [
    // Freight Yard
    [
        &[
            floor(4, 124, 80),
            floor(6, 106, 110),
            upper(8, 120, 37),
            upper(15, 164, 80),
        ],
        &[
            floor(2, 210, 130),
            floor(5, 177, 181),
            upper(7, 165, 134),
            upper(12, 170, 102),
        ],
        &[
            floor(1, 271, 85),
            floor(10, 205, 103),
            floor(4, 190, 91),
            upper(9, 257, 104),
            upper(5, 261, 53),
        ],
        &[
            floor(4, 340, 144),
            floor(13, 316, 117),
            floor(2, 355, 156),
            upper(8, 287, 166),
            upper(11, 285, 184),
        ],
        &[
            floor(6, 419, 82),
            floor(3, 383, 115),
            floor(10, 353, 91),
            upper(5, 403, 123),
            upper(12, 388, 131),
        ],
        &[
            floor(2, 495, 103),
            floor(1, 465, 85),
            floor(7, 462, 148),
            upper(9, 494, 57),
            upper(14, 490, 166),
        ],
        &[
            floor(4, 568, 88),
            floor(3, 523, 103),
            floor(13, 505, 91),
            upper(8, 538, 116),
            upper(11, 520, 45),
            upper(7, 496, 109),
        ],
        &[
            floor(2, 624, 157),
            floor(4, 606, 112),
            floor(16, 630, 175),
            upper(5, 622, 129),
            upper(8, 614, 184),
            upper(15, 570, 196),
        ],
    ],
    // Spillway
    [
        &[
            floor(2, 124, 100),
            floor(6, 118, 124),
            upper(5, 86, 134),
            upper(8, 87, 53),
        ],
        &[
            floor(1, 204, 160),
            floor(6, 225, 133),
            floor(3, 156, 151),
            upper(9, 233, 146),
            upper(12, 211, 98),
        ],
        &[
            floor(10, 265, 234),
            floor(4, 235, 210),
            floor(11, 247, 174),
            upper(5, 235, 228),
            upper(7, 302, 222),
        ],
        &[
            floor(2, 174, 295),
            floor(1, 228, 298),
            upper(9, 212, 310),
            upper(14, 170, 330),
        ],
        &[
            floor(4, 202, 416),
            floor(11, 166, 404),
            floor(6, 166, 365),
            upper(8, 155, 422),
            upper(15, 192, 342),
        ],
        &[
            floor(2, 210, 487),
            floor(13, 216, 454),
            floor(3, 165, 502),
            floor(7, 222, 436),
            upper(9, 155, 464),
            upper(5, 260, 495),
        ],
        &[
            floor(4, 303, 486),
            floor(15, 306, 513),
            floor(10, 255, 525),
            upper(5, 278, 529),
            upper(8, 266, 454),
        ],
        &[
            floor(1, 376, 532),
            floor(2, 355, 484),
            floor(16, 325, 496),
            upper(12, 384, 488),
            upper(7, 350, 552),
            upper(15, 320, 560),
        ],
    ],
    // Viaduct
    [
        &[
            floor(1, 124, 100),
            floor(3, 121, 124),
            upper(8, 100, 135),
            upper(12, 86, 56),
        ],
        &[
            floor(4, 192, 123),
            floor(2, 192, 84),
            floor(13, 144, 132),
            upper(5, 210, 97),
            upper(7, 182, 151),
        ],
        &[
            floor(6, 311, 134),
            floor(10, 269, 119),
            floor(1, 251, 116),
            upper(9, 334, 118),
            upper(8, 307, 70),
        ],
        &[
            floor(4, 365, 197),
            floor(13, 371, 176),
            floor(16, 383, 206),
            upper(7, 347, 222),
            upper(15, 302, 172),
            upper(12, 308, 201),
        ],
        &[
            floor(2, 447, 168),
            floor(6, 450, 192),
            upper(5, 414, 147),
            upper(9, 424, 127),
        ],
        &[
            floor(1, 483, 132),
            floor(3, 462, 132),
            floor(11, 462, 123),
            upper(7, 518, 126),
            upper(8, 438, 127),
        ],
        &[
            floor(4, 569, 120),
            floor(2, 584, 171),
            floor(10, 569, 183),
            upper(9, 583, 107),
            upper(14, 532, 120),
        ],
        &[
            floor(2, 677, 173),
            floor(3, 689, 131),
            floor(13, 635, 179),
            upper(5, 708, 162),
            upper(8, 652, 182),
            upper(15, 613, 138),
        ],
    ],
];

impl Fight {
    pub(in crate::nightfall) fn reinforcements(&self) -> &'static [Post] {
        self.route
            .run
            .as_ref()
            .filter(|r| r.practice.is_none())
            .map_or(&[], |r| POSTS[r.station][r.crew])
    }
}
