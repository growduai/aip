"""Production evidence belongs to one source revision and conversation turn."""
import json
import sqlite3
import unittest
import tempfile
from pathlib import Path

SQL = (Path(__file__).resolve().parents[1] / "src/app/production_progress.sql").read_text()


class Progress(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.addCleanup(self.db.close)
        self.db.executescript("""
            CREATE TABLE conversations(conversation_id,person_id,status);
            CREATE TABLE messages(conversation_id,seq,role,run_id);
            CREATE TABLE runs(run_id,conversation_id,person_id);
            CREATE TABLE tool_calls(run_id,tool_id,authz_result,params_summary);
            CREATE TABLE document_revisions(person_id,document_id,revision,content_hash);
            CREATE TABLE tasks(task_id,person_id,state);
            CREATE TABLE conversation_work(task_id,conversation_id,seq,origin_run,origin_kind,parent_task);
            CREATE TABLE reviews(task_id,revision,status,artifact_sha256);
            CREATE TABLE productions(production_id,person_id,source_sha256,capability);
            CREATE TABLE production_stages(production_id,task_id,state,operation,ordinal,stage_id);
            CREATE TABLE task_steps(task_id,kind,ordinal,status,input_refs,output_refs);
            CREATE TABLE capability_invocations(task_id,operation,capability_id,state,response_json);
            INSERT INTO conversations VALUES ('c','p','active');
            INSERT INTO messages VALUES ('c',1,'user','a'),('c',3,'user','b');
            INSERT INTO runs VALUES ('a','c','p'),('b','c','p');
            INSERT INTO document_revisions VALUES ('p','d',1,'hash');
            INSERT INTO tasks VALUES ('t','p','Completed');
            INSERT INTO conversation_work VALUES ('t','c',1,'a','conversation',NULL);
            INSERT INTO productions VALUES ('x','p','hash','aiv');
            INSERT INTO production_stages VALUES ('x','t','completed','render',3,'end');
            INSERT INTO task_steps VALUES ('t','deliver',2,'done',NULL,NULL);
            INSERT INTO capability_invocations VALUES ('t','render','aiv','completed',
                '{"artifacts":[{"kind":"video"}]}');
        """)
        self.db.executescript((Path(__file__).resolve().parents[1] /
                               'migrations/0046_pipeline_delivery.sql').read_text())
        self.db.execute("UPDATE productions SET final_stage_id='end',expected_kind='video'")
        for run, tool, expected in [('a', 'production.create', ['video']),
                                    ('a', 'draft.create', ['document', 'video']),
                                    ('b', 'production.create', ['video'])]:
            spec = json.dumps(dict(document='d', revision=1, expected=expected))
            self.db.execute("INSERT INTO tool_calls VALUES (?,?,'allowed',?)", (run, tool, spec))

    def rows(self):
        return [json.loads(row[0]) for row in self.db.execute(SQL, ('c', 'p'))]

    def test_same_source_different_turn(self):
        later, first = self.rows()
        self.assertEqual(first['expected'], ['document', 'video'])
        self.assertEqual(first['video_delivery_recorded'], 1)
        self.assertEqual(later['video_delivery_recorded'], 0)
        self.assertEqual(later['source_recorded'], 1)
        self.assertIsNone(self.db.execute(SQL, ('c', 'other')).fetchone())

    def test_combined_request_keeps_all_outputs(self):
        expected = ['document', 'interactive_html', 'video']
        self.db.execute("UPDATE tool_calls SET params_summary=? WHERE run_id='b'",
                        (json.dumps(dict(document='d', revision=1, expected=expected)),))
        later = self.rows()[0]
        self.assertEqual(later['expected'], expected)
        self.assertFalse(later['video_delivery_recorded'])

        self.assertIsNone(later['proposal_task'])
        self.db.executescript("""
            INSERT INTO tasks VALUES ('preview','p','ReviewRequired');
            INSERT INTO conversation_work VALUES ('preview','c',3,'b','conversation',NULL);
            INSERT INTO reviews VALUES ('preview',1,'returned','old'),('preview',2,'pending','hash');
        """)
        later = self.rows()[0]
        self.assertEqual(later['proposal_task'], 'preview')
        self.assertEqual(later['proposal_review'], 'pending')
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "session.sqlite"
            self.db.commit()
            copy = sqlite3.connect(path)
            self.db.backup(copy)
            copy.close()
            reopened = sqlite3.connect(path)
            self.addCleanup(reopened.close)
            self.assertEqual(json.loads(reopened.execute(SQL, ('c','p')).fetchone()[0]), later)
            reopened.execute("INSERT INTO tasks VALUES ('ambiguous','p','Planned')")
            reopened.execute("INSERT INTO conversation_work VALUES ('ambiguous','c',3,'b','conversation',NULL)")
            self.assertIsNone(json.loads(reopened.execute(SQL, ('c','p')).fetchone()[0])['proposal_task'])
        self.db.executescript("""
            UPDATE reviews SET status='accepted' WHERE revision=2;
            INSERT INTO tasks VALUES ('child','p','ReviewRequired');
            INSERT INTO conversation_work VALUES ('child','c',3,'b','task','preview');
            INSERT INTO task_steps VALUES ('child','tool',1,'done',
                json_object('content',CAST(json_object('options',json_object('source_task','preview','source_sha256','hash')) AS TEXT)),
                '{"artifacts":[{"kind":"video"}]}');
        """)
        self.assertFalse(self.rows()[0]['video_delivery_recorded'])
        self.db.execute("UPDATE tasks SET state='Completed'")
        self.assertTrue(self.rows()[0]['video_delivery_recorded'])
        self.db.execute("UPDATE reviews SET artifact_sha256='changed'")
        self.assertFalse(self.rows()[0]['video_delivery_recorded'])
        self.db.execute("UPDATE conversation_work SET origin_run='a' WHERE task_id='preview'")
        self.assertIsNone(self.rows()[0]['proposal_task'])

    def test_missing_evidence(self):
        for mutation in [
            "UPDATE productions SET source_sha256='another'",
            "UPDATE task_steps SET status='pending'",
            "UPDATE tasks SET state='ReviewRequired'",
            "UPDATE capability_invocations SET response_json='invalid'",
            "UPDATE capability_invocations SET response_json=replace(response_json,'video','storyboard')",
            "INSERT INTO production_stages VALUES ('x',NULL,'pending','final',4,'more')",
        ]:
            with self.subTest(mutation=mutation):
                self.db.execute('SAVEPOINT before_case')
                self.db.execute(mutation)
                self.assertFalse(self.rows()[1]['video_delivery_recorded'])
                self.db.execute('ROLLBACK TO before_case')


if __name__ == '__main__':
    unittest.main()
