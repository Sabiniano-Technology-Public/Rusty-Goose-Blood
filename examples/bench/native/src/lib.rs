//! A module for Python. It reads numpy's arrays where they are, and asks the part in Blood.
#[rustfmt::skip]
#[path = "../../src/contract.rs"]
mod contract;

#[pyo3::pymodule(gil_used = true)]
mod native {
    use super::contract::{Decision, JudgeAsk, Metric, Rules as Part, Step};
    use numpy::PyReadonlyArray1;
    use pyo3::{exceptions::PyRuntimeError, prelude::*};
    use tokio::runtime::Runtime;

    // Reduce short blocks first to limit rounding error without sorting the input.
    fn sum(values: &[f64]) -> f64 {
        if values.len() <= 128 {
            let mut lanes = [0.0; 8];
            let (chunks, rest) = values.as_chunks::<8>();
            for chunk in chunks {
                for i in 0..8 {
                    lanes[i] += chunk[i];
                }
            }
            return lanes.iter().chain(rest).sum();
        }
        let (left, right) = values.split_at(values.len() / 2);
        sum(left) + sum(right)
    }

    fn upper(values: &mut [f64], rank: usize) -> &mut [f64] {
        values.select_nth_unstable_by(rank, f64::total_cmp);
        &mut values[rank..]
    }

    /// Count, mean, the values that 50, 95 and 99 of 100 are below, and the highest.
    #[pyfunction]
    fn report(py: Python<'_>, values: PyReadonlyArray1<'_, f64>) -> PyResult<(usize, f64, f64, f64, f64, f64)> {
        let values = values.as_slice()?;
        if values.is_empty() {
            return Ok((0, 0.0, 0.0, 0.0, 0.0, 0.0));
        }
        // Only owned data may outlive the attached borrow. No concurrent writers,
        // including native code which can mutate an array independently of the GIL.
        let mut s = values.to_vec();
        Ok(py.detach(move || {
            let n = s.len();
            let mean = sum(&s) / n as f64;
            // Each subsequent rank lies in the previous upper partition. Include
            // its pivot because small inputs can give two percentiles the same rank.
            let [i, j, k] = [50, 95, 99].map(|percent| (n - 1) * percent / 100);
            let tail = upper(&mut s, i);
            let p50 = tail[0];
            let tail = upper(tail, j - i);
            let p95 = tail[0];
            let tail = upper(tail, k - j);
            let p99 = tail[0];
            let highest = tail.iter().copied().max_by(f64::total_cmp).unwrap_or(p99);
            (n, mean, p50, p95, p99, highest)
        }))
    }

    /// How many incidents there were. One opens after three values in a row over the limit, and closes with the first that isn't.
    #[pyfunction]
    fn incidents(values: PyReadonlyArray1<'_, f64>, limit: f64) -> PyResult<usize> {
        let values = values.as_slice()?;
        // Pack 32 comparisons at a time, oldest first. A run opens exactly
        // once where a low (or the start of the input) precedes three highs.
        // Retain the last three bits for runs crossing a block boundary.
        let mut count = 0;
        let mut carry = 0;
        let (blocks, rest) = values.as_chunks::<32>();
        for block in blocks {
            let mut mask = carry;
            for (i, value) in block.iter().enumerate() {
                mask |= u64::from(*value > limit) << (i + 3);
            }
            count += (!mask & (mask >> 1) & (mask >> 2) & (mask >> 3)).count_ones() as usize;
            carry = mask >> 32;
        }
        for value in rest {
            let high = *value > limit;
            count += usize::from(carry == 0b110 && high);
            carry = (carry >> 1) | (u64::from(high) << 2);
        }
        Ok(count)
    }

    /// The part in Blood, for Python.
    #[pyclass]
    struct Rules {
        part: Part,
        runtime: Runtime,
    }

    #[pymethods]
    impl Rules {
        #[new]
        fn new() -> PyResult<Self> {
            let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?;
            let part = runtime.block_on(Part::start()).map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
            Ok(Self { part, runtime })
        }

        fn judge(&self, py: Python<'_>, value: f64, limit: f64, failures: i64, incident_open: bool) -> PyResult<(&'static str, String)> {
            let ask = JudgeAsk { metric: Metric { value, limit, failures, incident_open } };
            let answer = py.detach(|| self.runtime.block_on(self.part.judge(&ask)));
            let Decision { step, why } = answer.map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
            let step = match step {
                Step::Nothing => "nothing",
                Step::Open => "open",
                Step::Close => "close",
            };
            Ok((step, why))
        }
    }
}
