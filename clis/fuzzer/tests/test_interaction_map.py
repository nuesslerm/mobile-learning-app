import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import unittest


REPO = Path(__file__).resolve().parents[3]
ANALYZER = REPO / "clis/fuzzer/analysis/src/cli.mts"
TYPESCRIPT = REPO / "frontend/mla-tamagui/node_modules/typescript"


@unittest.skipUnless(shutil.which("node") and TYPESCRIPT.is_dir(), "Needs the workspace TypeScript compiler")
class InteractionMapTests(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.workspace = Path(temp.name)
        self.app = self.workspace / "app"
        self.write("package.json", "{}")
        self.write("tsconfig.json", '{"compilerOptions":{"jsx":"preserve","moduleResolution":"bundler","module":"esnext","types":[]}}')
        (self.app / "node_modules").mkdir()
        (self.app / "node_modules/typescript").symlink_to(TYPESCRIPT.resolve(), target_is_directory=True)

    def write(self, filename, content):
        path = self.app / filename
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
        return path

    def analyze(self):
        result = subprocess.run(
            ["node", "--experimental-strip-types", str(ANALYZER), "map", str(self.workspace), "app"],
            capture_output=True, text=True, timeout=30, check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def test_given_sidebar_and_account_entries_when_mapped_then_entry_modes_remain_distinct(self):
        self.write("app/(content)/settings/index.tsx", 'export { default } from "../../../Settings";')
        self.write("Settings.tsx", """
            export default function Settings() {
              return <ScreenHeader testID="SettingsHeader" onBack={() => router.back()} />;
            }
        """)
        self.write("features/shell/src/ui/AppDrawerContent.tsx", """
            export const DESTINATIONS = [{ href: '/settings', label: 'Settings', testID: 'DrawerItemSettings' }] as const;
            export function AppDrawerContent() {
              const openAccount = () => router.push('/settings');
              return <Footer onAccount={openAccount} />;
            }
            const Footer = memo(function Footer({ onAccount }) {
              return <Pressable testID="AppDrawerAccount" onPress={onAccount} />;
            });
        """)

        result = self.analyze()
        self.assertEqual(result["routes"][0]["entryModes"], ["deep-link", "sidebar", "drawer-push"])
        candidates = {row["selector"]["value"]: row for row in result["interactions"]}
        self.assertEqual(candidates["DrawerItemSettings"]["entryMode"], "sidebar")
        self.assertEqual(candidates["AppDrawerAccount"]["action"], "push")
        self.assertEqual(candidates["AppDrawerAccount"]["target"], "/settings")
        self.assertEqual(candidates["SettingsHeader"]["route"], "/settings")

    def test_given_the_tamil_course_layout_when_mapped_then_back_uses_its_rendered_control(self):
        self.write("features/tamil-writing/ui/library/CourseLayout.tsx", """
            export function CourseLayout({ testID, onBack, header }) {
              return <View testID={testID}>{header ?? <CompactHeader onClose={onBack} />}</View>;
            }
        """)
        self.write("app/tamil/lesson.tsx", """
            import { CourseLayout } from '../../features/tamil-writing/ui/library/CourseLayout';
            export default function Lesson() {
              return <CourseLayout testID="LessonContainer" onBack={() => router.replace('/tamil')} />;
            }
        """)
        self.write("app/tamil/custom.tsx", """
            import { CourseLayout } from '../../features/tamil-writing/ui/library/CourseLayout';
            export default function Custom() {
              return <CourseLayout testID="CustomContainer" header={<OtherHeader />}
                onBack={() => router.replace('/tamil')} />;
            }
        """)
        rows = {row["route"]: row for row in self.analyze()["interactions"]}

        self.assertEqual(rows["/tamil/lesson"]["selector"], {"strategy": "text", "value": "Back"})
        self.assertEqual(rows["/tamil/lesson"]["target"], "/tamil")
        self.assertIsNone(rows["/tamil/custom"]["selector"])
        self.assertEqual(rows["/tamil/custom"]["resolution"], "unresolved")

    def test_given_data_driven_targets_and_a_sheet_when_mapped_then_guards_and_unknowns_survive(self):
        route = self.write("app/index.tsx", """
            export default function Home() {
              const [open, setOpen] = useState(false);
              return <>
                {ready && <Button testID="OpenPicker" onPress={() => setOpen(true)} />}
                <PageSheet testID="Picker" open={open} onClose={() => setOpen(false)} />
                {items.map(item => <Row testID={`Item-${item.id}`} onPress={() => router.push(item.href)} />)}
              </>;
            }
        """)

        first = self.analyze()["interactions"]
        self.assertEqual({row["action"] for row in first}, {"sheet-open", "sheet-close", "push"})
        opening = next(row for row in first if row["action"] == "sheet-open")
        template = next(row for row in first if row["action"] == "push")
        self.assertEqual(opening["target"], "Picker")
        self.assertEqual(opening["conditions"], [{"expression": "ready", "when": True}])
        self.assertTrue(template["template"])
        self.assertEqual(template["resolution"], "unresolved")
        self.assertEqual(template["targetExpression"], "item.href")

        route.write_text("\n\n" + route.read_text(encoding="utf-8"), encoding="utf-8")
        second = self.analyze()["interactions"]
        self.assertEqual([row["id"] for row in first], [row["id"] for row in second])
        self.assertEqual(second[0]["source"]["line"], first[0]["source"]["line"] + 2)
