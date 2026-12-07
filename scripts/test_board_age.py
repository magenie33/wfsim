"""Public monitor controls for a quiet sample, a stalled board and inconsistent reads."""
from datetime import datetime, timedelta, timezone
import unittest
from unittest.mock import patch

import check_board_age as board


class BoardAgeTest(unittest.TestCase):
    def setUp(self):
        now = datetime.now(timezone.utc)
        self.old = (now - timedelta(hours=12)).isoformat()
        self.fresh = (now - timedelta(minutes=10)).isoformat()
        self.sample = self.entry("torid", "", self.old)

    @staticmethod
    def entry(weapon, scene, stamp):
        return dict(weapon=weapon, scene=scene, ruler="standard_single_target",
                    published_at=stamp, revision="a" * 64, rows=1)

    def test_fresh_sample_needs_no_other_catalog_reads(self):
        sample = {**self.sample, "published_at": self.fresh}
        with patch.object(board, "fetch", side_effect=AssertionError("unexpected catalog read")):
            self.assertEqual(board.recent_publication("", sample, timedelta(hours=4)), sample)

    def test_visits_later_pages_and_scenes_before_declaring_a_stall(self):
        for fresh in (True, False):
            with self.subTest(fresh=fresh):
                last = self.entry("zarr", "sp200", self.fresh if fresh else self.old)
                pages = [
                    {"partitions": [self.sample], "next": None},
                    {"partitions": [self.entry("braton", "sp200", self.old)], "next": "braton/standard_single_target"},
                    {"partitions": [last], "next": None},
                ]
                with patch.object(board, "read_json", side_effect=[
                    {"names": ["meta.abc.json"]}, {"benchmarks": [{"cell_dir": None}, {"cell_dir": "sp200"}]},
                ]), patch.object(board, "fetch", side_effect=pages) as catalog:
                    if fresh:
                        self.assertEqual(board.recent_publication("", self.sample, timedelta(hours=4)), last)
                    else:
                        with self.assertRaisesRegex(ValueError, "no board publication"):
                            board.recent_publication("", self.sample, timedelta(hours=4))
                    self.assertEqual(catalog.call_args.kwargs["after"], "braton/standard_single_target")

    def test_sample_must_still_be_readable_at_the_selected_revision(self):
        page = {**self.sample, "after": 0, "count": 1, "rows": [{"benchmark": self.sample["ruler"]}]}
        for changes in [{}, {"revision": "b" * 64}, {"rows": []}, {"count": 2}]:
            with self.subTest(changes=changes), patch.object(board, "fetch", side_effect=[
                {"partitions": [self.sample]}, {**page, **changes}
            ]):
                if changes:
                    with self.assertRaisesRegex(ValueError, "first page"):
                        board.publication("", "torid", self.sample["ruler"])
                else:
                    self.assertEqual(board.publication("", "torid", self.sample["ruler"]), self.sample)


if __name__ == "__main__":
    unittest.main()
