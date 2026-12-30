"""Regression checks for the cached chapter comparison. No book downloads."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import public


class PublicCache(unittest.TestCase):
    def setUp(self):
        cache = tempfile.TemporaryDirectory()
        self.addCleanup(cache.cleanup)
        self.work = Path(cache.name)

    def write(self, name, keys):
        (self.work / name).write_text(''.join(json.dumps(dict(key=k)) + '\n' for k in keys), encoding='utf-8')

    def test_worker_count_does_not_change_coverage(self):
        self.write('all.jsonl', ['a', 'b', 'c', 'd'])
        self.write('in.0.jsonl', ['a', 'd'])
        self.write('in.1.jsonl', ['b'])
        self.write('in.2.jsonl', ['c'])
        for jobs in (1, 2, 4):
            with patch.object(public, 'JOBS', jobs):
                count = public.parts(self.work)
                self.assertEqual(count, 3)
                self.assertEqual(public.keys(public.lines(self.work, 'in', count)), ['a', 'd', 'b', 'c'])

    def test_incomplete_or_repeated_chapters_are_rejected(self):
        self.write('all.jsonl', ['a', 'b'])
        self.write('in.0.jsonl', ['a'])
        with self.assertRaises(SystemExit):
            public.parts(self.work)
        self.write('in.1.jsonl', ['a'])
        with self.assertRaises(ValueError):
            public.parts(self.work)
        self.write('all.jsonl', [])
        with self.assertRaises(ValueError):
            public.parts(self.work)


if __name__ == '__main__':
    unittest.main()
