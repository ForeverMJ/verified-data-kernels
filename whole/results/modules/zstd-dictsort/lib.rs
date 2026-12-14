#![crate_type = "cdylib"]

use std::ffi::{c_int, c_uchar, c_void};
use std::{ptr, slice};

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}

type Int = c_int;
type Byte = c_uchar;

const ALPHABET: usize = 256;
const PAIRS: usize = ALPHABET * ALPHABET;
const BLOCK: usize = 1024;
const INSERTION: usize = 8;

struct Allocation(*mut Int);

impl Allocation {
    fn new(words: usize) -> Self {
        Self(unsafe { malloc(words * std::mem::size_of::<Int>()).cast() })
    }
}

impl Drop for Allocation {
    fn drop(&mut self) {
        unsafe { free(self.0.cast()) }
    }
}

unsafe fn initialized_words<'a>(p: *mut Int, len: usize) -> &'a mut [Int] {
    ptr::write_bytes(p, 0, len);
    slice::from_raw_parts_mut(p, len)
}

#[inline]
fn pair(a: usize, b: usize) -> usize {
    (a << 8) | b
}

#[inline]
fn lg(n: usize) -> Int {
    if n == 0 { -1 } else { n.ilog2() as Int }
}

#[inline]
fn unmark(x: Int) -> usize {
    (if x < 0 { !x } else { x }) as usize
}

struct Stack<T, const N: usize> {
    slots: [T; N],
    len: usize,
}

impl<T: Copy, const N: usize> Stack<T, N> {
    fn new(empty: T) -> Self {
        Self { slots: [empty; N], len: 0 }
    }

    fn push(&mut self, value: T) {
        self.slots[self.len] = value;
        self.len += 1;
    }

    fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            None
        } else {
            self.len -= 1;
            Some(self.slots[self.len])
        }
    }
}

fn blockswap(sa: &mut [Int], a: usize, b: usize, n: usize) {
    for i in 0..n {
        sa.swap(a + i, b + i);
    }
}

fn fixdown(
    sa: &mut [Int],
    mut i: usize,
    size: usize,
    key: &impl Fn(Int) -> Int,
) {
    let value = sa[i];
    let v = key(value);
    loop {
        let mut child = 2 * i + 1;
        if child >= size {
            break;
        }
        let mut cv = key(sa[child]);
        let rv = key(sa[child + 1]);
        if cv < rv {
            child += 1;
            cv = rv;
        }
        if cv <= v {
            break;
        }
        sa[i] = sa[child];
        i = child;
    }
    sa[i] = value;
}

fn heapsort(sa: &mut [Int], key: &impl Fn(Int) -> Int) {
    let size = sa.len();
    let even = size % 2 == 0;
    let m = size - usize::from(even);
    if even && key(sa[m / 2]) < key(sa[m]) {
        sa.swap(m, m / 2);
    }
    for i in (0..m / 2).rev() {
        fixdown(sa, i, m, key);
    }
    if even {
        sa.swap(0, m);
        fixdown(sa, 0, m, key);
    }
    for i in (1..m).rev() {
        let value = sa[0];
        sa[0] = sa[i];
        fixdown(sa, 0, i, key);
        sa[i] = value;
    }
}

fn median3(
    sa: &[Int],
    key: &impl Fn(Int) -> Int,
    mut a: usize,
    mut b: usize,
    c: usize,
) -> usize {
    if key(sa[a]) > key(sa[b]) {
        std::mem::swap(&mut a, &mut b);
    }
    if key(sa[b]) > key(sa[c]) {
        if key(sa[a]) > key(sa[c]) { a } else { c }
    } else {
        b
    }
}

fn median5(sa: &[Int], key: &impl Fn(Int) -> Int, v: [usize; 5]) -> usize {
    let [mut a, mut b, mut c, mut d, mut e] = v;
    if key(sa[b]) > key(sa[c]) {
        std::mem::swap(&mut b, &mut c);
    }
    if key(sa[d]) > key(sa[e]) {
        std::mem::swap(&mut d, &mut e);
    }
    if key(sa[b]) > key(sa[d]) {
        std::mem::swap(&mut b, &mut d);
        std::mem::swap(&mut c, &mut e);
    }
    if key(sa[a]) > key(sa[c]) {
        std::mem::swap(&mut a, &mut c);
    }
    if key(sa[a]) > key(sa[d]) {
        std::mem::swap(&mut c, &mut e);
    }
    if key(sa[c]) > key(sa[d]) { d } else { c }
}

fn pivot(sa: &[Int], first: usize, last: usize, key: &impl Fn(Int) -> Int) -> usize {
    let len = last - first;
    let middle = first + len / 2;
    if len <= 32 {
        median3(sa, key, first, middle, last - 1)
    } else if len <= 512 {
        let q = len / 4;
        median5(sa, key, [first, first + q, middle, last - 1 - q, last - 1])
    } else {
        let q = len / 8;
        let a = median3(sa, key, first, first + q, first + 2 * q);
        let b = median3(sa, key, middle - q, middle, middle + q);
        let c = median3(sa, key, last - 1 - 2 * q, last - 1 - q, last - 1);
        median3(sa, key, a, b, c)
    }
}

// The range [first, middle) already consists of pivot-equal elements.
fn partition(
    sa: &mut [Int],
    first: usize,
    middle: usize,
    last: usize,
    v: Int,
    key: &impl Fn(Int) -> Int,
) -> (usize, usize) {
    let mut b = middle;
    while b < last && key(sa[b]) == v {
        b += 1;
    }
    let mut a = b;
    if b < last && key(sa[b]) < v {
        b += 1;
        while b < last {
            let x = key(sa[b]);
            if x > v {
                break;
            }
            if x == v {
                sa.swap(a, b);
                a += 1;
            }
            b += 1;
        }
    }

    let mut c = last - 1;
    while b < c && key(sa[c]) == v {
        c -= 1;
    }
    let mut d = c;
    if b < c && key(sa[c]) > v {
        c -= 1;
        while b < c {
            let x = key(sa[c]);
            if x < v {
                break;
            }
            if x == v {
                sa.swap(c, d);
                d -= 1;
            }
            c -= 1;
        }
    }

    while b < c {
        sa.swap(b, c);
        b += 1;
        while b < c {
            let x = key(sa[b]);
            if x > v {
                break;
            }
            if x == v {
                sa.swap(a, b);
                a += 1;
            }
            b += 1;
        }
        c -= 1;
        while b < c {
            let x = key(sa[c]);
            if x < v {
                break;
            }
            if x == v {
                sa.swap(c, d);
                d -= 1;
            }
            c -= 1;
        }
    }

    if a <= d {
        let left = b - a;
        let right = d + 1 - b;
        let s = (a - first).min(left);
        blockswap(sa, first, b - s, s);
        let s = right.min(last - d - 1);
        blockswap(sa, b, last - s, s);
        (first + left, last - right)
    } else {
        (first, last)
    }
}

struct Substrings<'a> {
    text: &'a [Byte],
    pa: &'a [Int],
}

impl Substrings<'_> {
    fn compare_bounds(&self, a: usize, ae: usize, b: usize, be: usize) -> Int {
        use std::cmp::Ordering;
        match self.text[a.min(ae)..ae].cmp(&self.text[b.min(be)..be]) {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        }
    }

    fn compare(&self, a: usize, b: usize, depth: usize) -> Int {
        self.compare_bounds(
            self.pa[a] as usize + depth,
            self.pa[a + 1] as usize + 2,
            self.pa[b] as usize + depth,
            self.pa[b + 1] as usize + 2,
        )
    }

    #[inline]
    fn key(&self, i: Int, depth: usize) -> Int {
        self.text[self.pa[i as usize] as usize + depth] as Int
    }
}

fn ss_insertionsort(s: &Substrings<'_>, sa: &mut [Int], depth: usize) {
    let last = sa.len();
    for i in (0..last - 1).rev() {
        let t = sa[i];
        let mut j = i + 1;
        loop {
            let r = s.compare(t as usize, sa[j] as usize, depth);
            if r <= 0 {
                if r == 0 {
                    sa[j] = !sa[j];
                }
                break;
            }
            loop {
                sa[j - 1] = sa[j];
                j += 1;
                if j == last || sa[j] >= 0 {
                    break;
                }
            }
            if j == last {
                break;
            }
        }
        sa[j - 1] = t;
    }
}

fn ss_partition(
    s: &Substrings<'_>,
    sa: &mut [Int],
    first: usize,
    last: usize,
    depth: usize,
) -> usize {
    let ended = |i: Int| {
        let i = i as usize;
        s.pa[i] as usize + depth >= s.pa[i + 1] as usize + 1
    };
    let mut a = first;
    let mut b = last;
    loop {
        while a < b && ended(sa[a]) {
            sa[a] = !sa[a];
            a += 1;
        }
        b -= 1;
        while a < b && !ended(sa[b]) {
            b -= 1;
        }
        if b <= a {
            break;
        }
        sa.swap(a, b);
        sa[a] = !sa[a];
        a += 1;
    }
    if first < a {
        sa[first] = !sa[first];
    }
    a
}

#[derive(Clone, Copy)]
struct SortTask {
    first: usize,
    last: usize,
    depth: usize,
    limit: Int,
}

impl SortTask {
    const EMPTY: Self = Self { first: 0, last: 0, depth: 0, limit: 0 };

    fn len(self) -> usize {
        self.last - self.first
    }

    fn new(first: usize, last: usize, depth: usize) -> Self {
        Self { first, last, depth, limit: lg(last - first) }
    }
}

// Keep equal-sized tasks in the same left, right, middle priority used by
// the substring and tandem-repeat introsorts.
fn schedule<T: Copy, const N: usize, const K: usize>(
    stack: &mut Stack<T, N>,
    mut jobs: [T; K],
    size: impl Fn(T) -> usize,
) -> Option<T> {
    for i in 1..K {
        let mut j = i;
        while j > 0 && size(jobs[j]) < size(jobs[j - 1]) {
            jobs.swap(j, j - 1);
            j -= 1;
        }
    }
    let mut run = None;
    for &job in jobs.iter().rev() {
        if size(job) > 1 {
            if let Some(other) = run.replace(job) {
                stack.push(other);
            }
        }
    }
    run
}

fn ss_mintrosort(s: &Substrings<'_>, sa: &mut [Int], first: usize, last: usize, depth: usize) {
    let mut stack = Stack::<_, 16>::new(SortTask::EMPTY);
    let mut job = Some(SortTask::new(first, last, depth));
    while let Some(SortTask { mut first, mut last, mut depth, mut limit }) = job {
        job = loop {
            if last - first <= INSERTION {
                if last - first > 1 {
                    ss_insertionsort(s, &mut sa[first..last], depth);
                }
                break stack.pop();
            }
            let key = |i| s.key(i, depth);
            if limit == 0 {
                heapsort(&mut sa[first..last], &key);
            }
            limit -= 1;
            if limit < 0 {
                let mut a = first + 1;
                let mut v = key(sa[first]);
                while a < last {
                    let x = key(sa[a]);
                    if x != v {
                        if a - first > 1 {
                            break;
                        }
                        first = a;
                        v = x;
                    }
                    a += 1;
                }
                if s.key(sa[first], depth - 1) < v {
                    first = ss_partition(s, sa, first, a, depth);
                }
                let left = SortTask::new(first, a, depth + 1);
                let right = SortTask { first: a, last, depth, limit: -1 };
                break schedule(&mut stack, [left, right], SortTask::len).or_else(|| stack.pop());
            }

            let p = pivot(sa, first, last, &key);
            let v = key(sa[p]);
            sa.swap(first, p);
            let (a, c) = partition(sa, first, first + 1, last, v, &key);
            if c - a == last - first {
                limit += 1;
                if s.key(sa[first], depth - 1) < v {
                    first = ss_partition(s, sa, first, last, depth);
                    limit = lg(last - first);
                }
                depth += 1;
            } else {
                let b = if v <= s.key(sa[a], depth - 1) {
                    a
                } else {
                    ss_partition(s, sa, a, c, depth)
                };
                let left = SortTask { first, last: a, depth, limit };
                let right = SortTask { first: c, last, depth, limit };
                let middle = SortTask::new(b, c, depth + 1);
                break schedule(&mut stack, [left, right, middle], SortTask::len)
                    .or_else(|| stack.pop());
            }
        };
    }
}

fn ss_inplacemerge(
    s: &Substrings<'_>,
    sa: &mut [Int],
    first: usize,
    mut middle: usize,
    mut last: usize,
    depth: usize,
) {
    loop {
        let tail = sa[last - 1];
        let p = unmark(tail);
        let mut a = first;
        let mut b = middle;
        while a < b {
            let mid = a + (b - a) / 2;
            if s.compare(unmark(sa[mid]), p, depth) < 0 {
                a = mid + 1;
            } else {
                b = mid;
            }
        }
        if a < middle {
            if s.compare(unmark(sa[a]), p, depth) == 0 {
                sa[a] = !sa[a];
            }
            sa[a..last].rotate_left(middle - a);
            last -= middle - a;
            middle = a;
            if first == middle {
                return;
            }
        }
        last -= 1;
        if tail < 0 {
            loop {
                last -= 1;
                if sa[last] >= 0 {
                    break;
                }
            }
        }
        if middle == last {
            return;
        }
    }
}

fn ss_mergeforward(
    s: &Substrings<'_>,
    sa: &mut [Int],
    first: usize,
    middle: usize,
    last: usize,
    buf: usize,
    depth: usize,
) {
    let end = buf + middle - first - 1;
    blockswap(sa, buf, first, middle - first);
    let (mut a, mut b, mut c) = (first, buf, middle);
    let t = sa[a];
    loop {
        let r = s.compare(sa[b] as usize, sa[c] as usize, depth);
        if r == 0 {
            sa[c] = !sa[c];
        }
        if r <= 0 {
            loop {
                sa[a] = sa[b];
                a += 1;
                if b == end {
                    sa[end] = t;
                    return;
                }
                sa[b] = sa[a];
                b += 1;
                if sa[b] >= 0 {
                    break;
                }
            }
        }
        if r >= 0 {
            loop {
                sa[a] = sa[c];
                a += 1;
                sa[c] = sa[a];
                c += 1;
                if c == last {
                    while b < end {
                        sa[a] = sa[b];
                        a += 1;
                        sa[b] = sa[a];
                        b += 1;
                    }
                    sa[a] = sa[b];
                    sa[b] = t;
                    return;
                }
                if sa[c] >= 0 {
                    break;
                }
            }
        }
    }
}

fn ss_mergebackward(
    s: &Substrings<'_>,
    sa: &mut [Int],
    first: usize,
    middle: usize,
    last: usize,
    buf: usize,
    depth: usize,
) {
    blockswap(sa, buf, middle, last - middle);
    let (mut a, mut b, mut c) = (last, buf + last - middle, middle);
    let t = sa[a - 1];
    loop {
        let r = s.compare(unmark(sa[b - 1]), unmark(sa[c - 1]), depth);
        if r >= 0 {
            while sa[b - 1] < 0 {
                sa[a - 1] = sa[b - 1];
                a -= 1;
                sa[b - 1] = sa[a - 1];
                b -= 1;
            }
            sa[a - 1] = if r == 0 { !sa[b - 1] } else { sa[b - 1] };
            a -= 1;
            if b == buf + 1 {
                sa[buf] = t;
                return;
            }
            sa[b - 1] = sa[a - 1];
            b -= 1;
        }
        if r <= 0 {
            loop {
                let value = sa[c - 1];
                sa[a - 1] = value;
                a -= 1;
                sa[c - 1] = sa[a - 1];
                c -= 1;
                if value >= 0 {
                    break;
                }
            }
            if c == first {
                while b > buf + 1 {
                    sa[a - 1] = sa[b - 1];
                    a -= 1;
                    sa[b - 1] = sa[a - 1];
                    b -= 1;
                }
                sa[a - 1] = sa[b - 1];
                sa[b - 1] = t;
                return;
            }
        }
    }
}

fn ss_swapmerge(
    s: &Substrings<'_>,
    sa: &mut [Int],
    mut first: usize,
    mut middle: usize,
    mut last: usize,
    buf: usize,
    bufsize: usize,
    depth: usize,
) {
    let mut stack = Stack::<_, 32>::new((0, 0, 0, 0u8));
    let mut check = 0;
    loop {
        if last - middle <= bufsize {
            if first < middle && middle < last {
                ss_mergebackward(s, sa, first, middle, last, buf, depth);
            }
        } else if middle - first <= bufsize {
            if first < middle {
                ss_mergeforward(s, sa, first, middle, last, buf, depth);
            }
        } else {
            let mut m = 0;
            let mut end = (middle - first).min(last - middle);
            while m < end {
                let h = m + (end - m) / 2;
                if s.compare(unmark(sa[middle + h]), unmark(sa[middle - h - 1]), depth) < 0 {
                    m = h + 1;
                } else {
                    end = h;
                }
            }
            if m != 0 {
                let (lm, rm) = (middle - m, middle + m);
                blockswap(sa, lm, middle, m);
                let (mut l, mut r, mut next) = (middle, middle, 0u8);
                if rm < last {
                    if sa[rm] < 0 {
                        sa[rm] = !sa[rm];
                        if first < lm {
                            loop {
                                l -= 1;
                                if sa[l] >= 0 {
                                    break;
                                }
                            }
                            next |= 4;
                        }
                        next |= 1;
                    } else if first < lm {
                        while sa[r] < 0 {
                            r += 1;
                        }
                        next |= 2;
                    }
                }
                if l - first <= last - r {
                    stack.push((r, rm, last, (next & 3) | (check & 4)));
                    middle = lm;
                    last = l;
                    check = (check & 3) | (next & 4);
                } else {
                    if next & 2 != 0 && r == middle {
                        next ^= 6;
                    }
                    stack.push((first, lm, l, (check & 3) | (next & 4)));
                    first = r;
                    middle = rm;
                    check = (next & 3) | (check & 4);
                }
                continue;
            }
            if s.compare(unmark(sa[middle - 1]), sa[middle] as usize, depth) == 0 {
                sa[middle] = !sa[middle];
            }
        }
        if check & 1 != 0
            || (check & 2 != 0
                && s.compare(unmark(sa[first - 1]), sa[first] as usize, depth) == 0)
        {
            sa[first] = !sa[first];
        }
        if check & 4 != 0
            && s.compare(unmark(sa[last - 1]), sa[last] as usize, depth) == 0
        {
            sa[last] = !sa[last];
        }
        match stack.pop() {
            Some(frame) => (first, middle, last, check) = frame,
            None => return,
        }
    }
}

fn sssort(
    s: &Substrings<'_>,
    sa: &mut [Int],
    mut first: usize,
    last: usize,
    mut buf: usize,
    mut bufsize: usize,
    lastsuffix: bool,
) {
    let depth = 2;
    first += usize::from(lastsuffix);
    let len = last - first;
    let reserve = if bufsize < BLOCK && bufsize < len {
        let limit = len.isqrt().min(BLOCK);
        if bufsize < limit { limit } else { 0 }
    } else {
        0
    };
    let middle = last - reserve;
    if reserve != 0 {
        buf = middle;
        bufsize = reserve;
    }
    let (mut a, mut i) = (first, 0usize);
    while BLOCK < middle - a {
        ss_mintrosort(s, sa, a, a + BLOCK, depth);
        let mut curbuf = a + BLOCK;
        let mut cursize = last - curbuf;
        if cursize <= bufsize {
            curbuf = buf;
            cursize = bufsize;
        }
        let (mut b, mut k, mut j) = (a, BLOCK, i);
        while j & 1 != 0 {
            ss_swapmerge(s, sa, b - k, b, b + k, curbuf, cursize, depth);
            b -= k;
            k *= 2;
            j >>= 1;
        }
        a += BLOCK;
        i += 1;
    }
    ss_mintrosort(s, sa, a, middle, depth);
    let mut k = BLOCK;
    while i != 0 {
        if i & 1 != 0 {
            ss_swapmerge(s, sa, a - k, a, middle, buf, bufsize, depth);
            a -= k;
        }
        k *= 2;
        i >>= 1;
    }
    if reserve != 0 {
        ss_mintrosort(s, sa, middle, last, depth);
        ss_inplacemerge(s, sa, first, middle, last, depth);
    }
    if lastsuffix {
        let id = sa[first - 1];
        let start = s.pa[id as usize] as usize + depth;
        let mut a = first;
        while a < last {
            let other = sa[a];
            if other >= 0 {
                let other = other as usize;
                if s.compare_bounds(
                    start,
                    s.text.len(),
                    s.pa[other] as usize + depth,
                    s.pa[other + 1] as usize + 2,
                ) <= 0
                {
                    break;
                }
            }
            sa[a - 1] = other;
            a += 1;
        }
        sa[a - 1] = id;
    }
}

struct TrBudget {
    chance: Int,
    remain: usize,
    increment: usize,
    count: usize,
}

impl TrBudget {
    fn check(&mut self, size: usize) -> bool {
        if size <= self.remain {
            self.remain -= size;
            true
        } else if self.chance == 0 {
            self.count += size;
            false
        } else {
            self.remain += self.increment - size;
            self.chance -= 1;
            true
        }
    }
}

fn tr_insertionsort(sa: &mut [Int], key: &impl Fn(Int) -> Int) {
    for a in 1..sa.len() {
        let t = sa[a];
        let mut b = a;
        while b > 0 {
            let r = key(t) - key(sa[b - 1]);
            if r >= 0 {
                if r == 0 {
                    sa[b - 1] = !sa[b - 1];
                }
                break;
            }
            loop {
                sa[b] = sa[b - 1];
                b -= 1;
                if b == 0 || sa[b - 1] >= 0 {
                    break;
                }
            }
        }
        sa[b] = t;
    }
}

fn tr_copy(
    isa: &mut [Int],
    sa: &mut [Int],
    first: usize,
    a: usize,
    b: usize,
    last: usize,
    depth: usize,
    partial: bool,
) {
    let v = b as Int - 1;
    let (mut c, mut d) = (first, a);
    let (mut lastrank, mut newrank) = (-1, -1);
    while c < d {
        let p = sa[c] as usize;
        if p >= depth && isa[p - depth] == v {
            let p0 = p - depth;
            sa[d] = p0 as Int;
            if partial {
                let rank = isa[p];
                if lastrank != rank {
                    lastrank = rank;
                    newrank = d as Int;
                }
                isa[p0] = newrank;
            } else {
                isa[p0] = d as Int;
            }
            d += 1;
        }
        c += 1;
    }
    if partial {
        lastrank = -1;
        for e in (first..d).rev() {
            let p = sa[e] as usize;
            let rank = isa[p];
            if lastrank != rank {
                lastrank = rank;
                newrank = e as Int;
            }
            isa[p] = newrank;
        }
    }
    let e = d;
    c = last;
    d = b;
    lastrank = -1;
    while e < d {
        c -= 1;
        let p = sa[c] as usize;
        if p >= depth && isa[p - depth] == v {
            let p0 = p - depth;
            d -= 1;
            sa[d] = p0 as Int;
            if partial {
                let rank = isa[p];
                if lastrank != rank {
                    lastrank = rank;
                    newrank = d as Int;
                }
                isa[p0] = newrank;
            } else {
                isa[p0] = d as Int;
            }
        }
    }
}

#[derive(Clone, Copy)]
struct TrTask {
    sort: SortTask,
    link: Option<usize>,
}

impl TrTask {
    const EMPTY: Self = Self { sort: SortTask::EMPTY, link: None };

    fn frame(first: usize, last: usize, depth: usize, limit: Int, link: Option<usize>) -> Self {
        Self { sort: SortTask { first, last, depth, limit }, link }
    }

    fn len(self) -> usize {
        self.sort.len()
    }
}

fn set_ranks(isa: &mut [Int], sa: &[Int], first: usize, last: usize) {
    let rank = last as Int - 1;
    for &p in &sa[first..last] {
        isa[p as usize] = rank;
    }
}

fn tr_introsort(
    isa: &mut [Int],
    sa: &mut [Int],
    first: usize,
    last: usize,
    incr: usize,
    budget: &mut TrBudget,
) {
    let mut stack = Stack::<_, 64>::new(TrTask::EMPTY);
    let mut job = Some(TrTask { sort: SortTask::new(first, last, incr), link: None });
    while let Some(TrTask { sort: SortTask { mut first, last, mut depth, mut limit }, link }) = job {
        job = loop {
            let frame = |first, last, depth, limit| TrTask::frame(first, last, depth, limit, link);
            match limit {
                -1 => {
                    let key = |p: Int| isa[p as usize + depth - incr];
                    let (a, b) = partition(sa, first, first, last, last as Int - 1, &key);
                    if a < last {
                        set_ranks(isa, sa, first, a);
                    }
                    if b < last {
                        set_ranks(isa, sa, a, b);
                    }
                    let mut child_link = link;
                    if b - a > 1 {
                        child_link = Some(stack.len);
                        stack.push(TrTask::frame(a, b, 0, 0, None));
                        stack.push(frame(first, last, depth - incr, -2));
                    }
                    let left = TrTask::frame(first, a, depth, lg(a - first), child_link);
                    let right = TrTask::frame(b, last, depth, lg(last - b), child_link);
                    break schedule(&mut stack, [left, right], TrTask::len).or_else(|| stack.pop());
                }
                -2 => {
                    let marker = stack.pop().unwrap().sort;
                    let partial = marker.limit != 0;
                    if partial {
                        if let Some(link) = link {
                            stack.slots[link].sort.limit = -1;
                        }
                    }
                    tr_copy(isa, sa, first, marker.first, marker.last, last, depth, partial);
                    break stack.pop();
                }
                -3 => {
                    while first < last && sa[first] >= 0 {
                        isa[sa[first] as usize] = first as Int;
                        first += 1;
                    }
                    if first == last {
                        break stack.pop();
                    }
                    let mut a = first;
                    while sa[a] < 0 {
                        sa[a] = !sa[a];
                        a += 1;
                    }
                    let p = sa[a] as usize;
                    let next = if isa[p] != isa[p + depth] { lg(a - first + 1) } else { -1 };
                    a += 1;
                    if a < last {
                        set_ranks(isa, sa, first, a);
                    }
                    if budget.check(a - first) {
                        let left = frame(first, a, depth + incr, next);
                        let right = frame(a, last, depth, -3);
                        break schedule(&mut stack, [left, right], TrTask::len)
                            .or_else(|| stack.pop());
                    }
                    if let Some(link) = link {
                        stack.slots[link].sort.limit = -1;
                    }
                    if last - a > 1 {
                        first = a;
                        continue;
                    }
                    break stack.pop();
                }
                _ => {}
            }

            let key = |p: Int| isa[p as usize + depth];
            if last - first <= INSERTION {
                tr_insertionsort(&mut sa[first..last], &key);
                limit = -3;
                continue;
            }
            if limit == 0 {
                heapsort(&mut sa[first..last], &key);
                let mut a = last - 1;
                while first < a {
                    let x = key(sa[a]);
                    while first < a && key(sa[a - 1]) == x {
                        a -= 1;
                        sa[a] = !sa[a];
                    }
                    if a == first {
                        break;
                    }
                    a -= 1;
                }
                limit = -3;
                continue;
            }
            limit -= 1;
            let p = pivot(sa, first, last, &key);
            sa.swap(first, p);
            let v = key(sa[first]);
            let (a, b) = partition(sa, first, first + 1, last, v, &key);
            if last - first == b - a {
                if budget.check(last - first) {
                    limit = lg(last - first);
                    depth += incr;
                    continue;
                }
                if let Some(link) = link {
                    stack.slots[link].sort.limit = -1;
                }
                break stack.pop();
            }

            let next = if isa[sa[a] as usize] != v { lg(b - a) } else { -1 };
            set_ranks(isa, sa, first, a);
            if b < last {
                set_ranks(isa, sa, a, b);
            }
            let left = frame(first, a, depth, limit);
            let right = frame(b, last, depth, limit);
            if b - a > 1 && budget.check(b - a) {
                let middle = frame(a, b, depth + incr, next);
                break schedule(&mut stack, [left, right, middle], TrTask::len)
                    .or_else(|| stack.pop());
            }
            if b - a > 1 {
                if let Some(link) = link {
                    stack.slots[link].sort.limit = -1;
                }
            }
            break schedule(&mut stack, [left, right], TrTask::len).or_else(|| stack.pop());
        };
    }
}

fn trsort(isa: &mut [Int], sa: &mut [Int]) {
    let n = sa.len();
    let mut budget = TrBudget { chance: lg(n) * 2 / 3, remain: n, increment: n, count: 0 };
    let mut depth = 1;
    while sa[0] > -(n as Int) {
        let (mut first, mut skip) = (0, 0);
        let mut unsorted = false;
        while first < n {
            let t = sa[first];
            if t < 0 {
                let len = (-t) as usize;
                first += len;
                skip += len;
                continue;
            }
            if skip != 0 {
                sa[first - skip] = -(skip as Int);
                skip = 0;
            }
            let last = isa[t as usize] as usize + 1;
            if last - first > 1 {
                budget.count = 0;
                tr_introsort(isa, sa, first, last, depth, &mut budget);
                if budget.count != 0 {
                    unsorted = true;
                } else {
                    skip = last - first;
                }
            } else if last - first == 1 {
                skip = 1;
            }
            first = last;
        }
        if skip != 0 {
            sa[first - skip] = -(skip as Int);
        }
        if !unsorted {
            break;
        }
        depth *= 2;
    }
}

fn sort_type_bstar(text: &[Byte], sa: &mut [Int], ba: &mut [Int], bb: &mut [Int]) -> usize {
    let n = text.len();
    let mut m = n;
    let mut i = n as Int - 1;
    let mut c0 = text[n - 1] as usize;
    while i >= 0 {
        let c1 = loop {
            let c1 = c0;
            ba[c1] += 1;
            i -= 1;
            if i < 0 {
                break c1;
            }
            c0 = text[i as usize] as usize;
            if c0 < c1 {
                break c1;
            }
        };
        if i >= 0 {
            bb[pair(c0, c1)] += 1;
            m -= 1;
            sa[m] = i;
            let mut c1 = c0;
            i -= 1;
            while i >= 0 {
                c0 = text[i as usize] as usize;
                if c0 > c1 {
                    break;
                }
                bb[pair(c1, c0)] += 1;
                c1 = c0;
                i -= 1;
            }
        }
    }
    m = n - m;

    let (mut i, mut j) = (0, 0);
    for (c0, start) in ba.iter_mut().enumerate() {
        let t = i + *start;
        *start = i + j;
        i = t + bb[pair(c0, c0)];
        for c1 in c0 + 1..ALPHABET {
            let star = pair(c0, c1);
            j += bb[star];
            bb[star] = j;
            i += bb[pair(c1, c0)];
        }
    }
    if m == 0 {
        return 0;
    }

    {
        let (work, pa) = sa.split_at_mut(n - m);
        for index in (0..m - 1).rev().chain(std::iter::once(m - 1)) {
            let p = pa[index] as usize;
            let bucket = pair(text[p] as usize, text[p + 1] as usize);
            bb[bucket] -= 1;
            work[bb[bucket] as usize] = index as Int;
        }
        let s = Substrings { text, pa };
        let mut end = m;
        for c0 in (0..ALPHABET - 1).rev() {
            if end == 0 {
                break;
            }
            for c1 in (c0 + 1..ALPHABET).rev() {
                let start = bb[pair(c0, c1)] as usize;
                if end - start > 1 {
                    let lastsuffix = work[start] == (m - 1) as Int;
                    sssort(&s, work, start, end, m, n - 2 * m, lastsuffix);
                }
                end = start;
            }
        }
    }

    {
        let (order, rest) = sa.split_at_mut(m);
        let isa = &mut rest[..m];
        let mut i = m;
        while i != 0 {
            if order[i - 1] >= 0 {
                let end = i;
                loop {
                    i -= 1;
                    isa[order[i] as usize] = i as Int;
                    if i == 0 || order[i - 1] < 0 {
                        break;
                    }
                }
                order[i] = i as Int - end as Int;
                if i <= 1 {
                    break;
                }
            }
            let rank = i as Int - 1;
            loop {
                i -= 1;
                if order[i] >= 0 {
                    isa[order[i] as usize] = rank;
                    break;
                }
                order[i] = !order[i];
                isa[order[i] as usize] = rank;
            }
        }
        trsort(isa, order);

        let mut i = n as Int - 1;
        let mut j = m;
        let mut c0 = text[n - 1];
        while i >= 0 {
            let mut c1 = c0;
            i -= 1;
            while i >= 0 {
                c0 = text[i as usize];
                if c0 < c1 {
                    break;
                }
                c1 = c0;
                i -= 1;
            }
            if i >= 0 {
                let t = i;
                c1 = c0;
                i -= 1;
                while i >= 0 {
                    c0 = text[i as usize];
                    if c0 > c1 {
                        break;
                    }
                    c1 = c0;
                    i -= 1;
                }
                j -= 1;
                order[isa[j] as usize] = if t == 0 || t - i > 1 { t } else { !t };
            }
        }
    }

    bb[pair(ALPHABET - 1, ALPHABET - 1)] = n as Int;
    let mut k = m as Int - 1;
    for c0 in (0..ALPHABET - 1).rev() {
        let mut i = ba[c0 + 1] - 1;
        for c1 in (c0 + 1..ALPHABET).rev() {
            let b = pair(c1, c0);
            let t = i - bb[b];
            bb[b] = i;
            i = t;
            let j = bb[pair(c0, c1)];
            while j <= k {
                sa[i as usize] = sa[k as usize];
                i -= 1;
                k -= 1;
            }
        }
        bb[pair(c0, c0 + 1)] = i - bb[pair(c0, c0)] + 1;
        bb[pair(c0, c0)] = i;
    }
    m
}

struct Samples<'a> {
    mask: usize,
    indexes: &'a mut [Int],
}

impl Samples<'_> {
    #[inline]
    fn record(&mut self, suffix: usize, row: usize) {
        if suffix & self.mask == 0 {
            self.indexes[suffix / (self.mask + 1) - 1] = row as Int;
        }
    }
}

fn construct<const BWT: bool>(
    text: &[Byte],
    sa: &mut [Int],
    ba: &mut [Int],
    bb: &mut [Int],
    m: usize,
    mut samples: Option<Samples<'_>>,
) -> usize {
    let n = text.len();
    if m != 0 {
        for c1 in (0..ALPHABET - 1).rev() {
            let first = bb[pair(c1, c1 + 1)];
            let mut j = ba[c1 + 1] - 1;
            let mut k = 0;
            let mut c2 = ALPHABET;
            while first <= j {
                let slot = j as usize;
                let mut s = sa[slot];
                if s > 0 {
                    if let Some(ref mut samples) = samples {
                        samples.record(s as usize, slot);
                    }
                    s -= 1;
                    let c0 = text[s as usize] as usize;
                    sa[slot] = if BWT { !(c0 as Int) } else { !(s + 1) };
                    if s > 0 && text[s as usize - 1] as usize > c0 {
                        s = !s;
                    }
                    if c0 != c2 {
                        if c2 != ALPHABET {
                            bb[pair(c1, c2)] = k;
                        }
                        c2 = c0;
                        k = bb[pair(c1, c2)];
                    }
                    sa[k as usize] = s;
                    k -= 1;
                } else if !BWT || s != 0 {
                    sa[slot] = !s;
                }
                j -= 1;
            }
        }
    }

    let mut c2 = text[n - 1] as usize;
    let mut k = ba[c2] as usize;
    sa[k] = if (text[n - 2] as usize) < c2 {
        if BWT {
            if let Some(ref mut samples) = samples {
                samples.record(n - 1, k);
            }
            !(text[n - 2] as Int)
        } else {
            !((n - 1) as Int)
        }
    } else {
        (n - 1) as Int
    };
    k += 1;

    let mut orig = 0;
    for i in 0..n {
        let mut s = sa[i];
        if s > 0 {
            if let Some(ref mut samples) = samples {
                samples.record(s as usize, i);
            }
            s -= 1;
            let c0 = text[s as usize] as usize;
            if BWT {
                sa[i] = c0 as Int;
            }
            if c0 != c2 {
                ba[c2] = k as Int;
                c2 = c0;
                k = ba[c2] as usize;
            }
            if BWT {
                if s > 0 && (text[s as usize - 1] as usize) < c0 {
                    if let Some(ref mut samples) = samples {
                        samples.record(s as usize, k);
                    }
                    s = !(text[s as usize - 1] as Int);
                }
            } else if s == 0 || (text[s as usize - 1] as usize) < c0 {
                s = !s;
            }
            sa[k] = s;
            k += 1;
        } else if !BWT || s != 0 {
            sa[i] = !s;
        } else {
            orig = i;
        }
    }
    orig
}

/// Sort the suffixes of `t` into `sa`.
///
/// # Safety
/// For a positive `n`, `t` must be readable for `n` bytes and `sa` writable
/// for `n` aligned C ints. These regions must not overlap.
#[no_mangle]
pub unsafe extern "C" fn divsufsort(
    t: *const Byte,
    sa: *mut Int,
    n: Int,
    _open_mp: Int,
) -> Int {
    if t.is_null() || sa.is_null() || n < 0 {
        return -1;
    }
    match n {
        0 => return 0,
        1 => {
            sa.write(0);
            return 0;
        }
        2 => {
            let m = usize::from(t.read() < t.add(1).read());
            sa.add(m ^ 1).write(0);
            sa.add(m).write(1);
            return 0;
        }
        _ => {}
    }

    let a = Allocation::new(ALPHABET);
    let b = Allocation::new(PAIRS);
    if a.0.is_null() || b.0.is_null() {
        return -2;
    }
    let n = n as usize;
    let text = slice::from_raw_parts(t, n);
    let sa = initialized_words(sa, n);
    let ba = initialized_words(a.0, ALPHABET);
    let bb = initialized_words(b.0, PAIRS);
    let m = sort_type_bstar(text, sa, ba, bb);
    construct::<false>(text, sa, ba, bb, m, None);
    0
}

/// Compute the Burrows–Wheeler transform and return its one-based primary index.
///
/// # Safety
/// For a positive `n`, `t` and `u` must be valid for `n` input and output
/// bytes, respectively. The input and output may be the same buffer. For
/// `n > 1`, a non-null `a` must provide `n` writable, aligned C ints. When
/// both sampling pointers are non-null, `num_indexes` must hold a byte and
/// `indexes` must hold `(n - 1) / stride` aligned C ints, where `stride` is
/// the greatest power of two not exceeding `n / 8`, or 1 if `n < 8`.
/// Workspace and sample outputs must be disjoint from all other regions.
#[no_mangle]
pub unsafe extern "C" fn divbwt(
    t: *const Byte,
    u: *mut Byte,
    a: *mut Int,
    n: Int,
    num_indexes: *mut Byte,
    indexes: *mut Int,
    _open_mp: Int,
) -> Int {
    if t.is_null() || u.is_null() || n < 0 {
        return -1;
    }
    if n <= 1 {
        if n == 1 {
            u.write(t.read());
        }
        return n;
    }

    let n = n as usize;
    let owned = if a.is_null() { Some(Allocation::new(n + 1)) } else { None };
    let work = owned.as_ref().map_or(a, |allocation| allocation.0);
    let a_bucket = Allocation::new(ALPHABET);
    let b_bucket = Allocation::new(PAIRS);
    if work.is_null() || a_bucket.0.is_null() || b_bucket.0.is_null() {
        return -2;
    }

    let sa = initialized_words(work, n);
    let ba = initialized_words(a_bucket.0, ALPHABET);
    let bb = initialized_words(b_bucket.0, PAIRS);
    let (primary, tail) = {
        let text = slice::from_raw_parts(t, n);
        let m = sort_type_bstar(text, sa, ba, bb);
        let samples = if num_indexes.is_null() || indexes.is_null() {
            None
        } else {
            let stride = 1usize << (n / 8).max(1).ilog2();
            let count = (n - 1) / stride;
            num_indexes.write(count as Byte);
            // All sample slots are produced by the induction passes.
            Some(Samples { mask: stride - 1, indexes: initialized_words(indexes, count) })
        };
        (construct::<true>(text, sa, ba, bb, m, samples), text[n - 1])
    };
    u.write(tail);
    for (i, &v) in sa[..primary].iter().enumerate() {
        u.add(i + 1).write(v as Byte);
    }
    for (i, &v) in sa.iter().enumerate().skip(primary + 1) {
        u.add(i).write(v as Byte);
    }
    primary as Int + 1
}
