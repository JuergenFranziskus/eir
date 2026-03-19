#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Layout {
    size: u64,
    align: u64,
}
impl Layout {
    pub fn new(size: u64, align: u64) -> Self {
        assert!(align.is_power_of_two());
        let round_up = size.checked_next_multiple_of(align);
        assert!(round_up.is_some());
        let round_up = round_up.unwrap();
        let signed: Result<i64, _> = round_up.try_into();
        assert!(signed.is_ok());

        Self { size, align }
    }

    pub fn size(self) -> u64 {
        self.size
    }
    pub fn align(self) -> u64 {
        self.align
    }

    pub fn pad_to_align(&mut self) {
        *self = self.padded_to_align();
    }
    pub fn padded_to_align(self) -> Self {
        let size = self.size.next_multiple_of(self.align);
        Self::new(size, self.align)
    }

    pub fn repeat(&mut self, n: u64) -> u64 {
        let (new, stride) = self.repeated(n);
        *self = new;
        stride
    }
    pub fn repeated(self, n: u64) -> (Self, u64) {
        let aligned = self.padded_to_align();
        let stride = aligned.size;
        let size = aligned.size.checked_mul(n).unwrap();
        let align = aligned.align;
        (Self::new(size, align), stride)
    }
    pub fn extend(&mut self, other: Self) -> u64 {
        let (new, offset) = self.extended(other);
        *self = new;
        offset
    }
    pub fn extended(self, other: Self) -> (Self, u64) {
        let size = self.size;
        let align = self.align.max(other.align);

        let Some(size) = size.checked_next_multiple_of(other.align) else {
            panic!()
        };
        let offset = size;
        let size = size + other.size;

        (Self::new(size, align), offset)
    }
}
