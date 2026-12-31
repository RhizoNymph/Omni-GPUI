; Scale::snap over arbitrary valid i32 endpoints and u32 step.
; offsets x and y are already clamped, nonnegative and relative to min.
; q is the Euclidean quotient of (offset + floor(step/2)) by step.
(set-logic QF_NIA)
(declare-const lo Int)
(declare-const hi Int)
(declare-const step Int)
(declare-const count Int)
(declare-const x Int)
(declare-const y Int)
(declare-const qx Int)
(declare-const qy Int)
(declare-const qq Int)
(define-fun rounded ((v Int) (q Int)) Bool
  (and (<= (* q step) (+ v (div step 2)))
       (< (+ v (div step 2)) (* (+ q 1) step))))
(assert (and (<= (- 2147483648) lo) (< lo hi) (<= hi 2147483647)
             (<= 1 step 4294967295) (> count 0) (= (- hi lo) (* count step))
             (<= 0 x y (- hi lo)) (rounded x qx) (rounded y qy) (rounded (* qx step) qq)))
; Refute a counterexample to range, representability, monotonicity or idempotence.
(assert (not (and (<= 0 qx qy count)
                  (<= lo (+ lo (* qx step)) hi)
                  (<= (+ y (div step 2)) 9223372036854775807)
                  (= qx qq))))
(check-sat)
