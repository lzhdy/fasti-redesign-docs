from __future__ import annotations

import unittest

from fasti_m1.runtime import Runtime


class EndocrinePlaneTests(unittest.TestCase):
    def test_hpa_rises_and_decays_toward_baseline(self):
        runtime = Runtime()
        baseline = runtime.endocrine.snapshot().hpa
        runtime.endocrine.trigger("hpa", 0.5, "threat")
        peak = runtime.endocrine.snapshot().hpa
        runtime.endocrine.advance(10)
        recovered = runtime.endocrine.snapshot().hpa

        self.assertGreater(peak, baseline)
        self.assertLess(recovered, peak)
        self.assertGreater(recovered, baseline)

    def test_endocrine_events_do_not_carry_emotion_labels(self):
        runtime = Runtime()
        runtime.endocrine.trigger("hpa", 0.5, "threat")
        event = runtime.audit.query()[-1]
        forbidden = {"fear", "anger", "trust", "love", "恐惧", "愤怒", "信任", "爱"}
        self.assertFalse(forbidden.intersection(str(event.payload).lower()))

    def test_negative_intensity_is_rejected(self):
        runtime = Runtime()
        with self.assertRaises(ValueError):
            runtime.endocrine.trigger("hpa", -0.1, "invalid")

    def test_subscriber_receives_slow_variable_snapshot(self):
        runtime = Runtime()
        seen = []
        runtime.endocrine.subscribe(seen.append)
        runtime.endocrine.trigger("hpa", 0.3, "threat")
        runtime.endocrine.advance(2)

        self.assertEqual(len(seen), 2)
        self.assertGreater(seen[0].hpa, seen[1].hpa)


if __name__ == "__main__":
    unittest.main()
