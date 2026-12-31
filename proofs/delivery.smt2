; Inductive safety model for crates/omni/src/delivery.rs.
; 0 saved, 1 dirty, 2 saving, 3 failed, 4 conflict.
; 0 edit, 1 issue, 2 retry, 3 ack, 4 failure, 5 conflict.
; A ticket is (attempt, revision). The live ticket has the latest attempt.
(set-logic QF_LIA)
(declare-const current Int)
(declare-const durable Int)
(declare-const active Int)
(declare-const attempt Int)
(declare-const status Int)
(declare-const event Int)
(declare-const reply-id Int)
(declare-const reply-rev Int)
(define-fun max64 () Int 18446744073709551615)
(define-fun invariant ((c Int) (d Int) (a Int) (n Int) (s Int)) Bool
  (and (<= 0 d c max64) (<= 0 n max64) (<= 0 s 4)
       (= (= s 0) (= c d))
       (ite (= s 2) (and (> n 0) (< d a) (<= a c)) (= a 0))))
; Base case includes every loadable revision.
(push)
(assert (<= 0 current max64))
(assert (not (invariant current current 0 0 0)))
(check-sat)
(pop)
(assert (invariant current durable active attempt status))
(assert (<= 0 event 5))
(define-fun edit () Bool (and (= event 0) (< current max64)))
(define-fun issue () Bool (and (= event 1) (= status 1) (< attempt max64)))
(define-fun retry () Bool (and (= event 2) (= status 3)))
(define-fun accept () Bool
  (and (>= event 3) (= status 2) (= reply-id attempt) (= reply-rev active)))
(define-fun success () Bool (and accept (= event 3)))
(define-fun new-c () Int (ite edit (+ current 1) current))
(define-fun new-d () Int (ite success reply-rev durable))
(define-fun new-a () Int (ite issue current (ite accept 0 active)))
(define-fun new-n () Int (ite issue (+ attempt 1) attempt))
(define-fun new-s () Int
  (ite (and edit (= status 0)) 1
  (ite issue 2 (ite retry 1
  (ite success (ite (= current reply-rev) 0 1)
  (ite accept (ite (= event 4) 3 4) status))))))
; Every step preserves the invariant, durable progress is monotone,
; stale replies are inert, and conflicts cannot silently return to saved.
(assert (not (and
  (invariant new-c new-d new-a new-n new-s)
  (<= durable new-d)
  (=> (not success) (= durable new-d))
  (=> (= status 4) (= new-s 4))
  (=> (and (>= event 3) (not accept))
      (and (= new-s status) (= new-a active) (= new-n attempt)
           (= new-d durable) (= new-c current))))))
(check-sat)
