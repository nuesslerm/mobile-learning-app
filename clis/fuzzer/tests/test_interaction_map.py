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
        edges = {edge["action"]: edge for edge in result["graph"]["edges"]}
        nodes = {node["id"]: node for node in result["graph"]["nodes"]}
        account = edges[candidates["AppDrawerAccount"]["id"]]
        sidebar = edges[candidates["DrawerItemSettings"]["id"]]
        self.assertEqual(account["from"], sidebar["from"])
        self.assertEqual(nodes[sidebar["from"]]["state"], {"kind": "overlay", "overlay": "sidebar", "open": True})
        self.assertEqual(nodes[sidebar["to"]]["route"], "/settings")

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

    def test_given_a_workspace_with_back_when_mapped_then_its_guarded_controls_are_reachable(self) -> None:
        self.write("app/index.tsx", """
            function Workspace({ inBrowser, onBack }: { inBrowser: boolean, onBack: () => void }) {
              const [selection, setSelection] = useState('');
              return <View>
                <Header onBack={onBack} />
                {inBrowser && <Pressable testID="ClearSelection" onPress={() => setSelection('')} />}
              </View>;
            }
            export default function Home() {
              return <Workspace inBrowser={active === 'browser'} onBack={() => router.back()} />;
            }
        """)
        result = self.analyze()
        workspace_back = next(row for row in result["interactions"] if row["element"] == "Workspace")
        self.assertEqual(workspace_back["action"], "back")
        clear = [row for row in result["interactions"] if (row["selector"] or {}).get("value") == "ClearSelection"]
        self.assertEqual(len(clear), 1)
        self.assertEqual(clear[0]["conditions"], [{"expression": "inBrowser", "when": True}])
        self.assertEqual(clear[0]["stateEffect"]["value"], {"kind": "literal", "value": ""})

    def test_given_pressables_without_test_ids_when_mapped_then_literal_labels_are_selectable(self) -> None:
        self.write("app/index.tsx", """
            function Guide({ label }) {
              return <Pressable onPress={() => router.push('/guide')}><Text>{label} ↗</Text></Pressable>;
            }
            export default function Home() {
              return <>
                <Pressable onPress={() => router.push('/topics')}>
                  <Icon name="book" /><PlacedText>Topics</PlacedText>
                </Pressable>
                <Pressable testID="Pick" onPress={() => router.push('/pick')}><Text>Pick</Text></Pressable>
                <Pressable onPress={() => router.push('/item')}><Text>{item.label}</Text></Pressable>
                <Guide label="Guide" />
              </>;
            }
        """)
        controls = {row["target"]: row["selector"] for row in self.analyze()["interactions"]}
        self.assertEqual(controls, {"/topics": {"strategy": "text", "value": "Topics"},
                                    "/pick": {"strategy": "id", "value": "Pick"}, "/item": None,
                                    "/guide": {"strategy": "text", "value": "Guide ↗"}})

    def test_given_a_row_open_callback_when_mapped_then_its_template_selects_the_rendered_row(self) -> None:
        self.write("app/list.tsx", """
            function Row({ row, onOpen, onSave }) {
              return <DenseActionRow testID={`Problem-${row.id}`} onPress={onOpen}
                trailing={<Pressable testID="Save" onPress={onSave} />} />;
            }
            export default function List() {
              return <FlatList renderItem={({ item }) =>
                <Row row={item} onOpen={() => router.push(`/details/${item.id}`)} />} />;
            }
        """)
        self.write("app/details/[id].tsx", "export default function Detail() { return <View />; }")

        result = self.analyze()
        action, = [row for row in result["interactions"] if row["event"] == "onOpen"]

        self.assertEqual(action["selector"], {
            "strategy": "id", "expression": "`Problem-${row.id}`", "templateParts": ["Problem-", ""],
        })
        edge = next(row for row in result["graph"]["edges"] if row["action"] == action["id"])
        self.assertEqual(edge["resolution"], "conditional")
        self.assertEqual(next(row["route"] for row in result["graph"]["nodes"] if row["id"] == edge["to"]), "/details/[id]")

    def test_given_a_readonly_tab_table_when_mapped_then_each_control_keeps_its_own_destination(self) -> None:
        self.write("app/index.tsx", """
            const tabs = [
              { label: 'Library', path: '/library' },
              { label: 'Topics', path: '/topics' },
              { label: 'Handwriting', path: '/handwriting' },
            ] as const;
            export default function Home({ selected }) {
              return <>{tabs.map(tab => {
                const active = selected === tab.label;
                return <Pressable testID={tab.label === 'Handwriting' ? 'HandwritingEntry' : `Tab-${tab.label}`}
                  onPress={() => { if (!active) router.navigate(tab.path); }} />;
              })}</>;
            }
        """)
        for route in ("library", "topics", "handwriting"):
            self.write(f"app/{route}.tsx", "export default function Tab() { return <View />; }")

        result = self.analyze()
        actions = result["interactions"]
        self.assertEqual([(a["selector"].get("value"), a["target"]) for a in actions],
                         [("Tab-Library", "/library"), ("Tab-Topics", "/topics"),
                          ("HandwritingEntry", "/handwriting")])
        self.assertEqual(len({a["id"] for a in actions}), 3)
        self.assertTrue(all({"expression": "!active", "when": True} in a["conditions"] for a in actions))
        self.assertTrue(all(e["to"] and e["resolution"] == "conditional" for e in result["graph"]["edges"]))

    def test_given_a_typed_editor_handle_when_mapped_then_history_requests_keep_their_runtime_rule(self) -> None:
        self.write("features/leetcode/ui/editor/EditorInput.tsx", """
            export type EditorInputHandle = { undo: () => void; redo: () => void };
        """)
        route = self.write("app/index.tsx", """
            import type { EditorInputHandle } from '../features/leetcode/ui/editor/EditorInput';
            export default function Editor({ ref, other }: {
              ref: { current: EditorInputHandle | null };
              other: { undo: () => void };
            }) {
              return <>
                <Pressable testID="Undo" onPress={() => ref.current?.undo()} />
                <Pressable testID="Redo" onPress={() => ref.current?.redo()} />
                <Pressable testID="Other" onPress={() => other.undo()} />
              </>;
            }
        """)
        original = route.read_text()
        route.write_text(original.replace("EditorInputHandle", "OtherHandle").replace(
            "import type { OtherHandle } from '../features/leetcode/ui/editor/EditorInput';",
            "type OtherHandle = { undo: () => void; redo: () => void };"))
        prior = {row["selector"]["value"]: row["id"] for row in self.analyze()["interactions"]}
        route.write_text(original)

        result = self.analyze()
        nodes = {row["id"]: row for row in result["graph"]["nodes"]}
        edges = {row["action"]: row for row in result["graph"]["edges"]}
        actions = {row["selector"]["value"]: row for row in result["interactions"]}
        self.assertEqual({name: row["id"] for name, row in actions.items()}, prior)
        for control in ("Undo", "Redo"):
            action = actions[control]
            edge = edges[action["id"]]
            self.assertEqual(action["editorHistory"]["operation"], control.lower())
            self.assertEqual(edge["resolution"], "conditional")
            self.assertEqual(nodes[edge["to"]]["state"]["kind"], "editor-history")
        self.assertEqual(edges[actions["Other"]["id"]]["resolution"], "unresolved")

    def test_given_a_clipboard_callback_when_mapped_then_read_and_guarded_insert_are_distinct(self) -> None:
        self.write("features/leetcode/ui/editor/EditorInput.tsx", """
            export type EditorInputHandle = { insertAtCursor: (text: string) => void };
        """)
        self.write("app/index.tsx", """
            import type { EditorInputHandle } from '../features/leetcode/ui/editor/EditorInput';
            import * as SystemClipboard from 'expo-clipboard';
            export default function Editor({ ref, other, selection }: {
              ref: { current: EditorInputHandle | null };
              other: { setStringAsync: (value: string) => void };
              selection: string;
            }) {
              const paste = useCallback(async () => {
                const text = await SystemClipboard.getStringAsync();
                if (text) ref.current?.insertAtCursor(text);
              }, [ref]);
              return <>
                <Pressable testID="Copy" disabled={!selection} onPress={() => void SystemClipboard.setStringAsync(selection)} />
                <Pressable testID="Paste" onPress={() => void paste()} />
                <Pressable testID="Other" onPress={() => other.setStringAsync(selection)} />
              </>;
            }
        """)

        result = self.analyze()
        actions = {name: [a for a in result["interactions"] if a["selector"]["value"] == name]
                   for name in ("Copy", "Paste", "Other")}
        copy, = actions["Copy"]
        read, insert = actions["Paste"]
        self.assertEqual(copy["clipboardEffect"]["operation"], "write")
        self.assertEqual(copy["conditions"], [{"expression": "!selection", "when": False}])
        self.assertEqual(read["clipboardEffect"]["operation"], "read")
        self.assertEqual(insert["editorInsert"]["expression"], "ref.current?.insertAtCursor")
        self.assertIn({"expression": "text", "when": True}, insert["conditions"])
        self.assertNotEqual(read["id"], insert["id"])
        edge = {row["action"]: row for row in result["graph"]["edges"]}
        self.assertTrue(all(edge[a["id"]]["to"] for a in (copy, read, insert)))
        self.assertEqual(edge[actions["Other"][0]["id"]]["resolution"], "unresolved")

    def test_given_done_callbacks_when_mapped_then_native_dismiss_and_editor_blur_are_distinct(self) -> None:
        self.write("features/leetcode/ui/editor/EditorInput.tsx", """
            export type EditorInputHandle = { blur: () => void };
        """)
        self.write("app/index.tsx", """
            import { Keyboard as NativeKeyboard } from 'react-native';
            import type { EditorInputHandle } from '../features/leetcode/ui/editor/EditorInput';
            function Toolbar({ onDone }: { onDone: () => void }) {
              return <Pressable testID="Done" onPress={() => { NativeKeyboard.dismiss(); onDone(); }} />;
            }
            export default function Editor({ ref, other }: {
              ref: { current: EditorInputHandle | null };
              other: { blur: () => void };
            }) {
              const finish = useCallback(() => ref.current?.blur(), [ref]);
              return <><Toolbar onDone={finish} />
                <Pressable testID="Other" onPress={() => other.blur()} /></>;
            }
        """)

        result = self.analyze()
        actions = {name: [a for a in result["interactions"] if a["selector"]["value"] == name]
                   for name in ("Done", "Other")}
        self.assertEqual([a.get("keyboardDismiss", {}).get("surface") for a in actions["Done"]], ["native", "editor"])
        self.assertEqual(actions["Done"][1]["conditions"], [{"expression": "ref.current?.blur", "when": True}])
        edges = {row["action"]: row for row in result["graph"]["edges"]}
        self.assertTrue(all(edges[a["id"]]["to"] for a in actions["Done"]))
        self.assertIsNone(edges[actions["Other"][0]["id"]]["to"])

    def test_given_a_readonly_state_facade_when_mapped_then_clear_writes_the_store_field(self) -> None:
        self.write("app/index.tsx", """
            import { create } from 'zustand';
            const usePage = create<{ element: string | null; clear: () => void }>(
              set => ({ element: null, clear: () => set({ element: null }) })
            );
            const page = { clear: () => usePage.getState().clear() } as const;
            const mutable = { clear: () => usePage.getState().clear() };
            export default function Screen() {
              const picked = usePage(state => state.element);
              return <>{picked && <Pressable testID="Context" onPress={page.clear} />}
                <Pressable testID="Mutable" onPress={mutable.clear} /></>;
            }
        """)

        result = self.analyze()
        actions = {a["selector"]["value"]: a for a in result["interactions"]}
        self.assertEqual(actions["Context"]["stateEffect"]["store"], "usePage")
        self.assertEqual(actions["Context"]["stateEffect"]["state"], "element")
        self.assertEqual(actions["Context"]["stateEffect"]["value"], {"kind": "literal", "value": None})
        self.assertIn({"expression": "picked", "when": True}, actions["Context"]["conditions"])
        self.assertEqual(actions["Mutable"]["resolution"], "unresolved")

    def test_given_a_runtime_tab_list_when_mapped_then_its_destination_is_unresolved(self) -> None:
        self.write("app/index.tsx", """
            export default function Home({ tabs }) {
              return <>{tabs.map(tab => <Pressable testID={`Tab-${tab.label}`}
                onPress={() => router.navigate(tab.path)} />)}</>;
            }
        """)

        result = self.analyze()
        self.assertEqual([edge["resolution"] for edge in result["graph"]["edges"]], ["unresolved"])

    def test_given_a_query_retry_control_when_mapped_then_its_refetch_effect_is_explicit(self) -> None:
        self.write("node_modules/@tanstack/react-query/index.d.ts", """
            export interface QueryResult { refetch: () => Promise<void>; }
            export declare function useQuery(): QueryResult;
        """)
        self.write("app/index.tsx", """
            import { useQuery } from '@tanstack/react-query';
            export default function Report() {
              const query = useQuery();
              const { refetch: reload } = query;
              return <>
                {report.status === 'unreachable' &&
                  <Button testID="Retry" onPress={() => { void reload(); }} />}
                <Button testID="Direct" onPress={query.refetch} />
                <Button testID="Unrelated" onPress={() => unrelated.refetch()} />
              </>;
            }
        """)
        data = self.analyze()
        actions = {row["selector"]["value"]: row for row in data["interactions"]}
        self.assertEqual(actions["Retry"]["queryRefetch"], "reload")
        self.assertEqual(actions["Direct"]["queryRefetch"], "query.refetch")
        self.assertEqual(actions["Unrelated"]["action"], "unknown-effect")
        edge = next(row for row in data["graph"]["edges"] if row["action"] == actions["Retry"]["id"])
        self.assertIsNotNone(edge["to"])
        target = next(row for row in data["graph"]["nodes"] if row["id"] == edge["to"])
        self.assertEqual(target["state"]["kind"], "query")

    def test_given_an_optional_retry_prop_when_mapped_then_only_reachable_retry_actions_are_reported(self) -> None:
        self.write("app/index.tsx", """
            function Message({ retry }: { retry?: () => void }) {
              return <View>{retry && <Button testID="Retry" onPress={retry} />}</View>;
            }
            export default function Home() {
              const [tried, setTried] = useState(false);
              return <>
                <Message />
                <Message retry={hasError ? () => setTried(true) : undefined} />
                <Message {...runtimeProps} />
              </>;
            }
        """)
        retries = [row for row in self.analyze()["interactions"] if row["selector"]["value"] == "Retry"]
        self.assertEqual(len(retries), 2)
        resolved = next(row for row in retries if row["action"] == "state-write")
        self.assertEqual(resolved["stateEffect"]["state"], "tried")
        self.assertIn({"expression": "hasError", "when": True}, resolved["conditions"])
        self.assertTrue(any(row["resolution"] == "unresolved" for row in retries))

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
        self.assertEqual({row["action"] for row in first}, {"sheet-open", "sheet-close", "state-write", "push"})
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

    def test_given_nested_callback_props_when_mapped_then_the_rendered_action_updates_route_state(self) -> None:
        self.write("app/index.tsx", """
            function Action({ commit }: { commit: (value: string) => void }) {
              return <Pressable testID="Confirm" onPress={() => commit('confirmed')} />;
            }
            function Panel({ save }: { save: (value: string) => void }) {
              return <Action commit={value => save(value)} />;
            }
            export default function Home() {
              const [status, setStatus] = useState('idle');
              return <Panel save={() => setStatus('confirmed')} />;
            }
        """)
        mapped = self.analyze()
        effects = [
            row["stateEffect"] for row in mapped["interactions"]
            if row["selector"] and row["selector"]["value"] == "Confirm"
            and row["action"] == "state-write"
        ]
        self.assertEqual(len(effects), 1)
        effect = effects[0]
        self.assertEqual(effect["state"], "status")
        self.assertEqual(effect["value"], {"kind": "literal", "value": "confirmed"})

    def test_given_a_state_setter_forwarded_through_props_when_called_then_the_filter_write_is_mapped(self) -> None:
        self.write("app/index.tsx", """
            type Filter = { job: string | null };
            function Run({ apply }: { apply: (filter: Filter) => void }) {
              return <Button testID="AllJobs" onPress={() => apply({ job: null })} />;
            }
            function Filters({ onFilter }: { onFilter: (filter: Filter) => void }) {
              return <Run apply={onFilter} />;
            }
            export default function Home() {
              const [filter, setFilter] = useState<Filter>({ job: 'build' });
              return <Filters onFilter={setFilter} />;
            }
        """)
        mapped = self.analyze()
        effect = next(row["stateEffect"] for row in mapped["interactions"]
                      if row["selector"]["value"] == "AllJobs" and row["action"] == "state-write")
        self.assertEqual(effect["state"], "filter")
        self.assertEqual(effect["value"], {"kind": "expression", "expression": "{ job: null }"})

    def test_given_step_selectors_when_mapped_then_they_update_the_selected_step(self) -> None:
        self.write("app/index.tsx", """
            type Selection = (key: string | null) => void;
            function Steps({ onSelect }: { onSelect: Selection }) {
              return <Button testID="Step" onPress={() => onSelect('build#2')} />;
            }
            export default function Home({ wide, openUnknown }: { wide: boolean; openUnknown: Selection }) {
              const [selected, setSelected] = useState<string | null>(null);
              return <>
                {wide ? <Steps testID="DesktopSteps" onSelect={setSelected} />
                  : <Steps testID="MobileSteps" onSelect={setSelected} />}
                <Other testID="Unknown" onSelect={openUnknown} />
              </>;
            }
        """)
        mapped = self.analyze()
        actions = {row["selector"]["value"]: row for row in mapped["interactions"]}
        for control, wide in (("DesktopSteps", True), ("MobileSteps", False)):
            self.assertEqual(actions[control]["stateEffect"]["state"], "selected")
            self.assertEqual(actions[control]["stateEffect"]["value"], {"kind": "input"})
            self.assertEqual(actions[control]["conditions"], [{"expression": "wide", "when": wide}])
        self.assertEqual(actions["Step"]["stateEffect"]["value"], {"kind": "literal", "value": "build#2"})
        self.assertEqual(actions["Unknown"]["resolution"], "unresolved")

    def test_given_forwarded_props_when_mapped_then_explicit_controls_override_spread_values(self) -> None:
        self.write("app/index.tsx", """
            type Actions = { open: (tab: string) => void; close: () => void };
            function Controls({ open, close }: Actions) {
              return <>
                <Button testID="Open" onPress={() => open('testcase')} />
                <Button testID="Close" onPress={() => close()} />
              </>;
            }
            function Wrapper({ close, ...rest }: Actions) {
              return <Controls {...rest} close={close} />;
            }
            export default function Home() {
              const controller = useController();
              const { reveal: open, hide } = controller;
              const callbacks = { open, close: open };
              return <Wrapper {...callbacks} close={hide} />;
            }
            function useController() {
              const [tab, setTab] = useState('hidden');
              const reveal = (next: string) => setTab(next);
              const hide = () => setTab('hidden');
              return { reveal, hide };
            }
        """)
        effects = {
            row["selector"]["value"]: row["stateEffect"]["value"]["value"]
            for row in self.analyze()["interactions"] if row["action"] == "state-write"
        }
        self.assertEqual(effects, {"Open": "testcase", "Close": "hidden"})

    def test_given_all_props_forwarded_when_mapped_then_the_wrapped_back_control_keeps_its_effects(self) -> None:
        self.write("app/index.tsx", """
            type Props = { onBack: () => void };
            function Panel(props: Props) {
              return <PanelBody {...props} />;
            }
            function PanelBody({ onBack }: Props) {
              const [page, setPage] = useState('detail');
              function back() {
                if (page === 'detail') setPage('overview');
                else onBack();
              }
              return <Header testID="Back" onBack={back} />;
            }
            export default function Home() {
              return <Panel onBack={() => router.replace('/workspace')} />;
            }
        """)
        result = self.analyze()
        actions = {row["action"]: row for row in result["interactions"] if row["element"] == "Header"}
        self.assertEqual(actions["state-write"]["stateEffect"]["value"]["value"], "overview")
        self.assertEqual(actions.get("replace", {}).get("target"), "/workspace")
        self.assertIn({"expression": "page === 'detail'", "when": False}, actions["replace"]["conditions"])

    def test_given_props_replaced_before_forwarding_when_mapped_then_the_original_callback_is_unproven(self) -> None:
        self.write("app/index.tsx", """
            type Props = { save: () => void };
            declare function fromRuntime(): Props;
            function Wrapper(props: Props) {
              props = fromRuntime();
              return <Action {...props} />;
            }
            function Action({ save }: Props) {
              return <Button testID="Save" onPress={save} />;
            }
            export default function Home() {
              return <Wrapper save={() => router.push('/saved')} />;
            }
        """)
        controls = [row for row in self.analyze()["interactions"] if row["element"] == "Button"]
        self.assertEqual(len(controls), 1)
        self.assertEqual(controls[0]["resolution"], "unresolved")
        self.assertIsNone(controls[0]["target"])

    def test_given_an_opaque_spread_when_mapped_then_it_can_shadow_an_earlier_callback(self) -> None:
        self.write("app/index.tsx", """
            type Props = { save: () => void };
            declare function fromRuntime(): Props;
            function Action({ save }: Props) {
              return <Button testID="Save" onPress={() => save()} />;
            }
            export default function Home() {
              const [saved, setSaved] = useState(false);
              return <Action save={() => setSaved(true)} {...fromRuntime()} />;
            }
        """)
        self.assertEqual(
            [row["action"] for row in self.analyze()["interactions"]
             if row["selector"] and row["selector"]["value"] == "Save"],
            ["unknown-effect"],
        )

    def test_given_a_typed_hook_returning_actions_when_mapped_then_the_ui_controls_keep_their_state_writes(self) -> None:
        self.write("practice.ts", """
            type Practice = { reveal: () => void; restart: () => void };
            export function usePractice(): Practice {
              const [visible, setVisible] = useState(false);
              const [error, setError] = useState('');
              const reveal = () => setVisible(true);
              function restart() {
                if (busy) return;
                try {
                  restore();
                  setVisible(false);
                } catch {
                  setError('Restore failed');
                }
              }
              return { reveal, restart };
            }
        """)
        self.write("app/index.tsx", """
            import { usePractice } from '../practice';
            export default function Home() {
              const practice = usePractice();
              return <>
                <Button testID="Reveal" onPress={practice.reveal} />
                <Button testID="Restart" onPress={() => practice.restart()} />
              </>;
            }
        """)
        effects = {
            (row["selector"]["value"], row["stateEffect"]["state"]): row
            for row in self.analyze()["interactions"] if row["action"] == "state-write"
        }
        self.assertEqual(effects["Reveal", "visible"]["stateEffect"]["value"], {"kind": "literal", "value": True})
        self.assertEqual(effects["Restart", "visible"]["stateEffect"]["value"], {"kind": "literal", "value": False})
        self.assertEqual(effects["Restart", "visible"]["conditions"], [{"expression": "busy", "when": False}])
        self.assertIn({"expression": "An exception was thrown", "when": True}, effects["Restart", "error"]["conditions"])

    def test_given_a_factory_with_alternative_returns_when_mapped_then_the_action_stays_unresolved(self) -> None:
        self.write("app/index.tsx", """
            function usePractice(): { reveal: () => void } {
              const [visible, setVisible] = useState(false);
              if (blocked) return { reveal: () => setVisible(false) };
              return { reveal: () => setVisible(true) };
            }
            export default function Home() {
              const practice = usePractice();
              return <Button testID="Reveal" onPress={practice.reveal} />;
            }
        """)
        actions = self.analyze()["interactions"]
        self.assertEqual(len(actions), 1)
        self.assertEqual(actions[0]["resolution"], "unresolved")

    def test_given_a_template_url_when_mapped_then_only_a_unique_route_is_linked(self) -> None:
        self.write("app/index.tsx", """
            export default function Home({ id }) {
              return <>
                <Pressable testID="Details" onPress={() => router.push(`/details/${id}?origin=home`)} />
                <Pressable testID="Partial" onPress={() => router.push(`/details/pre-${id}`)} />
                <Pressable testID="Missing" onPress={() => router.push(`/missing/${id}`)} />
              </>;
            }
        """)
        for route in ("app/details/[id].tsx", "app/details/new.tsx"):
            self.write(route, 'export default function Detail() { return <View />; }')
        result = self.analyze()
        actions = {action["selector"]["value"]: action for action in result["interactions"]}
        edges = {edge["action"]: edge for edge in result["graph"]["edges"]}
        nodes = {node["id"]: node for node in result["graph"]["nodes"]}
        linked = edges[actions["Details"]["id"]]
        self.assertEqual(linked["resolution"], "conditional")
        self.assertEqual(nodes[linked["to"]]["route"], "/details/[id]")
        self.assertIsNone(actions["Details"]["target"])
        self.assertIsNone(edges[actions["Partial"]["id"]]["to"])
        self.assertIsNone(edges[actions["Missing"]["id"]]["to"])

    def test_given_imported_route_builders_when_mapped_then_route_templates_and_paths_are_linked(self) -> None:
        self.write("routes.ts", """
            export function collection(name: string) {
              return { pathname: '/catalog', params: { name } } as const;
            }
            export function chat(id: string, context?: string) {
              const route = `/thread/${encodeURIComponent(id)}`;
              return context ? `${route}?context=${encodeURIComponent(context)}` : route;
            }
            export function unknown(path: string) { return path; }
        """)
        self.write("app/index.tsx", """
            import { collection, chat, unknown } from '../routes';
            export default function Home({ name, context }) {
              const collectionHref = collection(name);
              return <>
                <Link testID="Catalog" href={collectionHref} />
                <Button testID="Chat" onPress={() => router.push(chat(name, context))} />
                <Button testID="Unknown" onPress={() => router.push(unknown(name))} />
              </>;
            }
        """)
        for route in ("app/catalog.tsx", "app/thread/[id].tsx"):
            self.write(route, 'export default function Detail() { return <View />; }')
        result = self.analyze()
        actions = {action["id"]: action for action in result["interactions"]}
        nodes = {node["id"]: node for node in result["graph"]["nodes"]}
        destinations = {}
        for edge in result["graph"]["edges"]:
            control = actions[edge["action"]]["selector"]["value"]
            destinations.setdefault(control, set()).add(nodes[edge["to"]]["route"] if edge["to"] else None)
        self.assertEqual(destinations, {"Catalog": {"/catalog"}, "Chat": {"/thread/[id]"}, "Unknown": {None}})

    def test_given_a_route_builder_with_early_returns_when_mapped_then_each_return_keeps_its_guard(self) -> None:
        self.write("routes.ts", """
            export function run(id: string, place?: string) {
              if (!place) return `/runs/${id}`;
              return `/runs/${id}?job=${encodeURIComponent(place)}`;
            }
        """)
        self.write("app/index.tsx", """
            import { run } from '../routes';
            export default function Home({ id, place }) {
              return <Button testID="Run" onPress={() => router.push(run(id, place))} />;
            }
        """)
        self.write("app/runs/[id].tsx", "export default function Detail() { return null; }")
        result = self.analyze()
        nodes = {node["id"]: node for node in result["graph"]["nodes"]}
        edges = result["graph"]["edges"]
        self.assertEqual(len(edges), 2)
        self.assertEqual([nodes[edge["to"]]["route"] for edge in edges], ["/runs/[id]"] * 2)
        self.assertEqual([edge["conditions"] for edge in edges], [
            [{"expression": "!place", "when": True}], [{"expression": "!place", "when": False}],
        ])

    def test_given_a_conditional_viewer_when_mapped_then_only_revealing_writes_link_to_its_view(self) -> None:
        self.write("app/index.tsx", """
            export default function Home({ source }) {
              const [viewing, setViewing] = useState(false);
              const [hidden, setHidden] = useState(true);
              const [visible, setVisible] = useState(false);
              const [tab, setTab] = useState(false);
              return <>
                <Button testID="Open" onPress={() => setViewing(true)} />
                <Button testID="Close" onPress={() => setViewing(false)} />
                <Button testID="Reveal" onPress={() => setHidden(false)} />
                <Button testID="EnableTab" onPress={() => setTab(true)} />
                <Button testID="OpenOptions" onPress={() => setVisible(true)} />
                {source && viewing ? <ChatImageViewer testID="AttachmentViewer" /> : null}
                {!hidden && <Sheet testID="PreviewSheet" />}
                {tab && <OptionSheet testID="Options" open={visible} />}
              </>;
            }
        """)
        result = self.analyze()
        actions = {action["id"]: action for action in result["interactions"]}
        branches = {row["selector"]["value"]: row for row in result["renderBranches"]}
        for view, action in (("AttachmentViewer", "Open"), ("PreviewSheet", "Reveal"), ("Options", "OpenOptions")):
            branch = branches[view]
            self.assertEqual(branch["status"], "overlay")
            triggers = [trigger for edge in result["graph"]["renderEdges"] if edge["branch"] == branch["id"]
                        for trigger in edge["triggers"]]
            self.assertEqual([actions[trigger]["selector"]["value"] for trigger in triggers], [action])

    def test_given_a_promise_continuation_when_mapped_then_route_and_failure_effects_are_guarded(self) -> None:
        self.write("app/index.tsx", """
            declare function save(): Promise<void>;
            export default function Home() {
              const [error, setError] = useState(false);
              return <Button testID="Continue" onPress={() => {
                void save().then(() => router.push('/next'), () => setError(true));
              }} />;
            }
        """)
        self.write("app/next.tsx", "export default function Next() { return null; }")
        effects = {row["action"]: row for row in self.analyze()["interactions"]}
        self.assertEqual(effects["push"]["target"], "/next")
        self.assertEqual(effects["push"]["conditions"], [{"expression": "save() fulfilled", "when": True}])
        self.assertEqual(effects["state-write"]["stateEffect"]["state"], "error")
        self.assertEqual(effects["state-write"]["conditions"], [{"expression": "save() rejected", "when": True}])

    def test_given_an_untyped_then_handler_when_mapped_then_the_destination_remains_unresolved(self) -> None:
        self.write("app/index.tsx", """
            export default function Home({ runtime }) {
              return <Button testID="Continue" onPress={() => runtime.then(() => router.push('/next'))} />;
            }
        """)
        self.write("app/next.tsx", "export default function Next() { return null; }")
        self.assertEqual(
            [row["action"] for row in self.analyze()["interactions"] if row["selector"]["value"] == "Continue"],
            ["unknown-effect"],
        )

    def test_given_simple_viewer_callbacks_when_mapped_then_closing_starts_at_the_overlay(self) -> None:
        self.write("app/index.tsx", """
            export default function Home() {
              const [viewing, setViewing] = useState(false);
              return <>
                <Thumbnail testID="OpenPhoto" onOpen={() => setViewing(true)} />
                {viewing && <PhotoViewer testID="Photo" onClose={() => setViewing(false)} />}
              </>;
            }
        """)
        mapped = self.analyze()
        actions = {action["action"]: action for action in mapped["interactions"]}
        edges = {edge["action"]: edge for edge in mapped["graph"]["edges"]}
        nodes = {node["id"]: node for node in mapped["graph"]["nodes"]}
        opening = edges[actions["open"]["id"]]
        closing = edges[actions["close"]["id"]]
        self.assertEqual(nodes[opening["to"]]["state"]["value"], {"kind": "literal", "value": True})
        self.assertEqual(nodes[closing["to"]]["state"]["value"], {"kind": "literal", "value": False})
        self.assertEqual(nodes[closing["from"]]["state"]["status"], "overlay")

    def test_given_an_overlay_clears_a_selection_when_mapped_then_close_keeps_its_state_write(self) -> None:
        self.write("app/index.tsx", """
            export default function Home() {
              const [picked, setPicked] = useState(initialPhoto);
              return picked && <PhotoViewer testID="Photo" onClose={() => setPicked(undefined)} />;
            }
        """)
        mapped = self.analyze()
        action = next(row for row in mapped["interactions"] if row["action"] == "close")
        edge = next(row for row in mapped["graph"]["edges"] if row["action"] == action["id"])
        self.assertEqual(action["stateEffect"]["state"], "picked")
        self.assertEqual(action["stateEffect"]["value"], {"kind": "expression", "expression": "undefined"})
        self.assertIsNotNone(edge["to"])

    def test_given_overlay_cleanup_when_mapped_then_the_close_tracks_only_proven_visibility_writes(self) -> None:
        self.write("app/index.tsx", """
            import { WorkspaceOptions } from '@lib/skin/ui';
            export default function Home({ pending }: { pending: boolean }) {
              const [options, setOptions] = useState(false);
              const [sheet, setSheet] = useState(false);
              const [guarded, setGuarded] = useState(false);
              const [choice, setChoice] = useState('default');
              function closeSheet() {
                setChoice('');
                setSheet(false);
              }
              return <>
                <WorkspaceOptions testID="Options" visible={options} onClose={() => {
                  setChoice('');
                  setOptions(false);
                }} />
                {sheet && <SessionTabsSheet testID="Tabs" visible onClose={closeSheet} />}
                {guarded && <OptionsSheet testID="Guarded" visible onClose={() => {
                  setChoice('');
                  if (!pending) setGuarded(false);
                }} />}
              </>;
            }
        """)
        mapped = self.analyze()
        edges = {row["action"]: row for row in mapped["graph"]["edges"]}
        nodes = {row["id"]: row for row in mapped["graph"]["nodes"]}
        closes = {row["selector"]["value"]: row for row in mapped["interactions"] if row["action"] == "close"}
        for control, state in (("Options", "options"), ("Tabs", "sheet")):
            row = closes[control]
            self.assertEqual(row["stateEffect"]["state"], state)
            self.assertEqual(row["stateEffect"]["value"], {"kind": "literal", "value": False})
            self.assertEqual(nodes[edges[row["id"]]["from"]]["state"]["status"], "overlay")
        self.assertIsNone(edges[closes["Guarded"]["id"]]["to"])

    def test_given_back_leaves_a_guarded_view_when_mapped_then_cancellation_and_the_return_are_distinct(self) -> None:
        self.write("app/index.tsx", """
            import { useState } from 'react';
            declare const unrelated: { abort(): void };
            declare const active: { current: AbortController | null };
            export default function Home() {
              const [selection, setSelection] = useState<string | undefined>();
              const [error, setError] = useState('');
              return <>
                {selection && <Header testID="Back" onBack={() => {
                  active.current?.abort();
                  active.current = null;
                  setError('');
                  setSelection(undefined);
                }} />}
                <Button testID="Unrelated" onPress={() => unrelated.abort()} />
              </>;
            }
        """)
        mapped = self.analyze()
        actions = mapped["interactions"]
        rows = [row for row in actions if (row["selector"] or {}).get("value") == "Back"]
        back = next(row for row in rows if row["action"] == "back")
        self.assertEqual(back["stateEffect"]["state"], "selection")
        cancel = next(row for row in rows if row["action"] == "abort-request")
        self.assertEqual(cancel["abortRequest"], "active.current?.abort()")
        self.assertIn({"expression": "active.current", "when": True}, cancel["conditions"])
        self.assertIn({"expression": "selection", "when": True}, back["conditions"])
        self.assertNotIn({"expression": "active.current", "when": True}, back["conditions"])
        unknown = next(row for row in actions if (row["selector"] or {}).get("value") == "Unrelated")
        self.assertEqual(unknown["resolution"], "unresolved")

    def test_given_focus_gated_route_actions_when_mapped_then_history_and_fallback_stay_distinct(self) -> None:
        self.write("features/leetcode/ui/useRouteAction.ts", """
            export function useRouteAction() {
              return (action: () => void) => { if (available.current) action(); };
            }
            export function useRouteNavigation() {
              const leave = useRouteAction();
              return { leave, pushRoute: (href: string) => leave(() => router.push(href)) };
            }
            export function backOrReplace(fallback: string) {
              if (router.canGoBack()) router.back();
              else router.replace(fallback);
            }
        """)
        self.write("features/leetcode/ui/dismissOverlayRoute.ts", """
            import { useRouteAction, backOrReplace } from './useRouteAction';
            export function useDismissOverlayRoute(id?: string) {
              const leave = useRouteAction();
              return useCallback(() => leave(() => backOrReplace(id ? `/leetcode/${id}` : '/')), [leave, id]);
            }
        """)
        self.write("app/leetcode/[id].tsx", "export default function Editor() { return null; }")
        self.write("app/index.tsx", """
            import { backOrReplace, useRouteNavigation } from '../features/leetcode/ui/useRouteAction';
            import { useDismissOverlayRoute } from '../features/leetcode/ui/dismissOverlayRoute';
            export default function Home({ id }: { id: string }) {
              const { leave, pushRoute } = useRouteNavigation();
              const dismiss = useDismissOverlayRoute(id);
              return <>
                <Header testID="Back" onClose={() => leave(() => backOrReplace('/'))} />
                <Button testID="Editor" onPress={() => pushRoute('/leetcode/[id]')} />
                <Button testID="Dismiss" onPress={dismiss} />
              </>;
            }
        """)
        mapped = self.analyze()
        actions = mapped["interactions"]
        edges = {row["action"]: row for row in mapped["graph"]["edges"]}
        nodes = {row["id"]: row for row in mapped["graph"]["nodes"]}
        for control in ("Back", "Dismiss"):
            rows = [row for row in actions if (row["selector"] or {}).get("value") == control]
            history = next(row for row in rows if row["action"] == "back")
            self.assertEqual(nodes[edges[history["id"]]["to"]]["state"]["kind"], "history")
            self.assertIn({"expression": "router.canGoBack()", "when": True}, history["conditions"])
            targets = {nodes[edges[row["id"]]["to"]]["route"] for row in rows if row["action"] == "replace"}
            self.assertEqual(targets, {"/"} if control == "Back" else {"/", "/leetcode/[id]"})
            self.assertTrue(all({"expression": "focused screen can start a navigation action", "when": True}
                                in row["conditions"] for row in rows))
        editor = next(row for row in actions if (row["selector"] or {}).get("value") == "Editor")
        self.assertIn({"expression": "focused screen can start a navigation action", "when": True}, editor["conditions"])

    def test_given_direct_keyboard_dismiss_and_parent_drawer_dispatch_when_mapped_then_both_resolve(self) -> None:
        self.write("node_modules/react-native/index.d.ts", """
            export const Keyboard: { dismiss: () => void };
            export const View: unknown;
        """)
        self.write("app/index.tsx", """
            import { Keyboard } from 'react-native';
            declare const navigation: { getParent: () => { dispatch: (action: { type: string }) => void } | undefined };
            export default function Home() {
              const openDrawer = useCallback(() => {
                navigation.getParent()?.dispatch({ type: 'OPEN_DRAWER' });
              }, []);
              return <>
                <SearchPill testID="Search" onSubmit={Keyboard.dismiss} />
                <IconButton testID="Menu" onPress={openDrawer} />
              </>;
            }
        """)
        mapped = self.analyze()
        actions = mapped["interactions"]
        edges = {row["action"]: row for row in mapped["graph"]["edges"]}
        nodes = {row["id"]: row for row in mapped["graph"]["nodes"]}
        search = next(row for row in actions if (row["selector"] or {}).get("value") == "Search")
        self.assertEqual(search["action"], "keyboard-dismiss")
        self.assertEqual(search["keyboardDismiss"], {"surface": "native", "expression": "Keyboard.dismiss"})
        self.assertEqual(search["resolution"], "conditional")
        self.assertEqual(nodes[edges[search["id"]]["to"]]["state"]["kind"], "keyboard-dismiss")
        menu = next(row for row in actions if (row["selector"] or {}).get("value") == "Menu")
        self.assertEqual(menu["action"], "drawer-open")
        self.assertEqual(menu["conditions"], [{"expression": "navigation.getParent()", "when": True}])
        self.assertEqual(nodes[edges[menu["id"]]["to"]]["state"], {"kind": "overlay", "overlay": "sidebar", "open": True})

    def test_given_share_set_params_and_satisfies_map_when_analyzed_then_all_resolve(self) -> None:
        self.write("node_modules/react-native/index.d.ts", """
            export const Share: { share: (content: { url?: string; message?: string }) => Promise<unknown> };
        """)
        self.write("app/settings.tsx", "export default function Settings() { return null; }")
        self.write("app/index.tsx", """
            import { Share } from 'react-native';
            const ITEMS = [
              { href: '/', testID: 'RowHome' },
              { href: '/settings', testID: 'RowSettings' },
            ] as const satisfies readonly { href: string; testID: string }[];
            function Row({ testID, onSelect }: { testID: string; onSelect: () => void }) {
              return <Pressable testID={testID} onPress={onSelect} />;
            }
            export default function Home() {
              const goTo = (href: string) => {
                if (href === '/settings') router.push('/settings');
                else router.replace(href);
              };
              return <>
                <Button testID="Share" onPress={() => { void Share.share({ url: 'https://example.com' }); }} />
                <Gallery testID="Params" onOpen={(next: string) => router.setParams({ section: next })} />
                {ITEMS.map((item) => <Row key={item.href} testID={item.testID} onSelect={() => goTo(item.href)} />)}
              </>;
            }
        """)
        mapped = self.analyze()
        actions = mapped["interactions"]
        edges = {row["action"]: row for row in mapped["graph"]["edges"]}
        nodes = {row["id"]: row for row in mapped["graph"]["nodes"]}
        share = next(row for row in actions if (row["selector"] or {}).get("value") == "Share")
        self.assertEqual(share["action"], "share-request")
        self.assertEqual(nodes[edges[share["id"]]["to"]]["state"]["kind"], "share-request")
        params = next(row for row in actions if (row["selector"] or {}).get("value") == "Params")
        self.assertEqual(params["action"], "route-params")
        self.assertEqual(nodes[edges[params["id"]]["to"]]["state"]["kind"], "route-params")
        replaces = {nodes[edges[row["id"]]["to"]]["route"] for row in actions
                    if row["action"] == "replace" and row["event"] == "onSelect"}
        self.assertEqual(replaces, {"/", "/settings"})

    def test_given_orca_settings_tables_when_mapped_then_internal_routes_and_external_links_expand(self) -> None:
        self.write("features/coding-agent/src/domain/ports.ts", """
            export interface ExternalLinksPort { open(url: string): Promise<void>; }
        """)
        self.write("app/coding-agent/appearance-settings.tsx", "export default function Appearance() { return null; }")
        self.write("app/coding-agent/about.tsx", "export default function About() { return null; }")
        self.write("app/index.tsx", """
            import type { ExternalLinksPort } from '../features/coding-agent/src/domain/ports';
            const MENU = [
              { id: 'appearance', label: 'Appearance', destination: '/coding-agent/appearance-settings' },
              { id: 'about', label: 'About', destination: '/coding-agent/about' },
            ] as const;
            const EXTERNAL = [
              { id: 'privacy', label: 'Privacy Policy', url: 'https://orca.dev/privacy' },
            ] as const;
            declare const nav: { push: (href: string) => void };
            declare const externalLinks: ExternalLinksPort;
            export default function Home() {
              return <>
                {MENU.map((item) => <Row key={item.id} label={item.label} onPress={() => nav.push(item.destination)} />)}
                {EXTERNAL.map((item) => <Row key={item.id} label={item.label} onPress={() => void externalLinks.open(item.url)} />)}
              </>;
            }
        """)
        mapped = self.analyze()
        actions = mapped["interactions"]
        edges = {row["action"]: row for row in mapped["graph"]["edges"]}
        nodes = {row["id"]: row for row in mapped["graph"]["nodes"]}
        pushes = {row["selector"]["value"]: nodes[edges[row["id"]]["to"]]["route"]
                  for row in actions if row["action"] == "push"}
        self.assertEqual(pushes, {"Appearance": "/coding-agent/appearance-settings", "About": "/coding-agent/about"})
        privacy = next(row for row in actions if (row["selector"] or {}).get("value") == "Privacy Policy")
        self.assertEqual(privacy["action"], "open-url")
        self.assertEqual(privacy["target"], "https://orca.dev/privacy")
        self.assertEqual(nodes[edges[privacy["id"]]["to"]]["state"], {
            "kind": "external", "host": "orca.dev", "label": "External · orca.dev",
        })

    def test_given_bottom_sheet_buttons_when_mapped_then_the_correct_callbacks_follow_dismissal(self) -> None:
        self.write("app/index.tsx", """
            import { BottomSheet } from '@lib/skin/ui';
            declare function makeCallback(): () => void;
            export default function Home({ dismiss }: { dismiss: () => void }) {
              const [visible, setVisible] = useState(true);
              const [draft, setDraft] = useState('draft');
              return <>
                {visible && <BottomSheet onClose={() => setVisible(false)}>
                  {(close) => <>
                    <Button testID="Cancel" onPress={() => close()} />
                    <Button testID="Discard" onPress={() => close(() => {
                      setVisible(false);
                      setDraft('');
                    })} />
                    <Button testID="Computed" onPress={() => close(makeCallback())} />
                  </>}
                </BottomSheet>}
                <Button testID="Unknown" onPress={() => dismiss()} />
              </>;
            }
        """)
        mapped = self.analyze()
        actions = mapped["interactions"]
        for control, callback in (("Cancel", "onClose"), ("Discard", "after")):
            button = [row for row in actions if (row["selector"] or {}).get("value") == control]
            request = next(row for row in button if row["action"] == "sheet-dismiss")
            self.assertEqual(request["sheetDismiss"]["callback"], callback)
            self.assertIn({"expression": "visible", "when": True}, request["conditions"])
            writes = [row for row in button if row["action"] == "state-write"]
            self.assertIn("visible", [row["stateEffect"]["state"] for row in writes])
            self.assertEqual(any(row["stateEffect"]["state"] == "draft" for row in writes), control == "Discard")
            self.assertTrue(all({"expression": "sheet dismissal completed", "when": True} in row["conditions"] for row in writes))
        unknown = next(row for row in actions if (row["selector"] or {}).get("value") == "Unknown")
        self.assertEqual(unknown["resolution"], "unresolved")
        computed = next(row for row in actions if (row["selector"] or {}).get("value") == "Computed")
        self.assertEqual(computed["resolution"], "unresolved")

    def test_given_an_explicit_forwarded_action_when_mapped_then_the_first_write_keeps_the_control_id(self) -> None:
        fixture = """
            function Toggle(props: { toggle: () => void }) {
              return <Pressable testID="Fullscreen" onPress={props.toggle} />;
            }
            function Workspace({ change }: { change: () => void }) {
              const [controls, setControls] = useState(false);
              return <Toggle toggle={() => { change(); setControls(true); }} />;
            }
            export default function Home() {
              const [fullscreen, setFullscreen] = useState(false);
              return <Workspace change={() => setFullscreen(true)} />;
            }
        """
        self.write("app/index.tsx", fixture)
        original = next(row for row in self.analyze()["interactions"] if row["element"] == "Pressable")
        self.assertEqual(original["resolution"], "unresolved")
        self.write("app/index.tsx", fixture.replace("Toggle(props:", "Toggle({ toggle }:").replace("props.toggle", "toggle"))
        mapped = {row["stateEffect"]["state"]: row for row in self.analyze()["interactions"]
                  if row["element"] == "Pressable" and "stateEffect" in row}
        self.assertEqual(set(mapped), {"fullscreen", "controls"})
        self.assertEqual(mapped["fullscreen"]["id"], original["id"])

    def test_given_browser_connection_controls_when_mapped_then_requests_keep_arguments_and_connection_guard(self) -> None:
        self.write("features/coding-agent/src/domain/workspaceTabs/tabs.ts", """
            export interface BrowserConnection {
              history(delta: number): void;
              reload(): void;
            }
        """)
        self.write("app/index.tsx", """
            import type { BrowserConnection } from '../features/coding-agent/src/domain/workspaceTabs/tabs';
            declare const connection: BrowserConnection | null;
            declare const unrelated: { reload(): void };
            export default function Home() {
              return <>
                <Pressable testID="Back" onPress={() => connection?.history(-1)} />
                <Pressable testID="Reload" onPress={() => connection?.reload()} />
                <Pressable testID="Other" onPress={() => unrelated.reload()} />
              </>;
            }
        """)
        result = self.analyze()
        actions = {row["selector"]["value"]: row for row in result["interactions"]}
        back = actions["Back"]
        self.assertEqual(back["browserRequest"], {
            "operation": "history", "expression": "connection?.history(-1)", "requiresConnection": True,
        })
        self.assertIn({"expression": "connection", "when": True}, back["conditions"])
        self.assertEqual(actions["Reload"]["browserRequest"]["operation"], "reload")
        self.assertNotIn("browserRequest", actions["Other"])
        edges = {edge["action"]: edge for edge in result["graph"]["edges"]}
        nodes = {node["id"]: node for node in result["graph"]["nodes"]}
        self.assertEqual(nodes[edges[back["id"]]["to"]]["state"]["label"], "Browser history requested")
        self.assertIsNone(edges[actions["Other"]["id"]]["to"])

    def test_given_browser_reconnect_when_mapped_then_it_is_distinct_from_a_command_on_an_open_socket(self) -> None:
        self.write("features/coding-agent/src/state/workspaceTabs/browserConnectionStore.ts", """
            export function createBrowserConnectionStore() {
              return {
                reconnect() {
                  disconnect();
                  if (listeners.size > 0) connect();
                },
              };
            }
        """)
        self.write("app/index.tsx", """
            import { createBrowserConnectionStore } from '../features/coding-agent/src/state/workspaceTabs/browserConnectionStore';
            const stream = createBrowserConnectionStore();
            export default function Home() {
              return <Pressable testID="Reconnect" onPress={() => stream.reconnect()} />;
            }
        """)
        result = self.analyze()
        action = result["interactions"][0]
        self.assertEqual(action.get("browserRequest"), {
            "operation": "reconnect", "expression": "stream.reconnect()", "requiresConnection": False,
        })
        edge = result["graph"]["edges"][0]
        self.assertEqual(edge["resolution"], "conditional")
        node = next(row for row in result["graph"]["nodes"] if row["id"] == edge["to"])
        self.assertEqual(node["state"]["label"], "Browser reconnect requested")

    def test_given_terminal_controls_when_mapped_then_requests_preserve_connection_guards(self) -> None:
        self.write("node_modules/expo-clipboard/index.d.ts", "export function getStringAsync(): Promise<string>;")
        self.write("features/coding-agent/src/domain/workspaceTabs/tabs.ts", """
            export interface TerminalConnection {
              resize(cols: number, rows: number): void;
              write(text: string): void;
            }
        """)
        self.write("features/coding-agent/src/state/workspaceTabs/terminalConnectionStore.ts", """
            export function createTerminalConnectionStore() {
              return { reconnect() { disconnect(); if (listeners.size > 0) connect(); } };
            }
        """)
        self.write("app/index.tsx", """
            import type { TerminalConnection } from '../features/coding-agent/src/domain/workspaceTabs/tabs';
            import { createTerminalConnectionStore } from '../features/coding-agent/src/state/workspaceTabs/terminalConnectionStore';
            declare const connection: TerminalConnection | null;
            declare const unrelated: { resize(cols: number, rows: number): void };
            const stream = createTerminalConnectionStore();
            export default function Home({ failed }: { failed: boolean }) {
              return <>
                {failed && <Pressable testID="Reconnect" onPress={() => stream.reconnect()} />}
                <Pressable testID="Fit" onPress={() => connection?.resize(80, 24)} />
                <Pressable testID="Paste" onPress={() => void import('expo-clipboard')
                  .then(module => module.getStringAsync())
                  .then(value => { if (value) connection?.write(value); })} />
                <Pressable testID="Other" onPress={() => unrelated.resize(80, 24)} />
              </>;
            }
        """)
        result = self.analyze()
        actions = {row["selector"]["value"]: row for row in result["interactions"]}
        self.assertEqual(actions["Reconnect"]["terminalRequest"], {
            "operation": "reconnect", "expression": "stream.reconnect()", "requiresConnection": False,
        })
        self.assertEqual(actions["Reconnect"]["conditions"], [{"expression": "failed", "when": True}])
        self.assertEqual(actions["Fit"]["terminalRequest"], {
            "operation": "resize", "expression": "connection?.resize(80, 24)", "requiresConnection": True,
        })
        self.assertEqual(actions["Fit"]["conditions"], [{"expression": "connection", "when": True}])
        paste = {row["action"]: row for row in result["interactions"] if row["selector"]["value"] == "Paste"}
        self.assertEqual(set(paste), {"clipboard", "terminal-request"})
        self.assertEqual(paste["clipboard"]["clipboardEffect"]["operation"], "read")
        self.assertIn({"expression": "value", "when": True}, paste["terminal-request"]["conditions"])
        self.assertTrue(any("getStringAsync()) fulfilled" in condition["expression"]
                            for condition in paste["terminal-request"]["conditions"]))
        edges = {row["action"]: row for row in result["graph"]["edges"]}
        self.assertEqual(edges[actions["Reconnect"]["id"]]["resolution"], "conditional")
        self.assertEqual(edges[actions["Fit"]["id"]]["resolution"], "conditional")
        self.assertIsNone(edges[actions["Other"]["id"]]["to"])

    def test_given_a_literal_link_prop_when_forwarded_then_the_external_host_is_preserved(self) -> None:
        self.write("app/index.tsx", """
            import { Linking } from 'react-native';
            function LinkControl({ url }: { url: string }) {
              return <Pressable testID="Source" onPress={() => void Linking.openURL(url)} />;
            }
            function Lesson({ source }: { source: string }) {
              return <LinkControl url={source} />;
            }
            export default function Home() {
              return <Lesson source="https://example.test/lesson" />;
            }
        """)
        result = self.analyze()
        row = next(action for action in result["interactions"] if action["selector"]["value"] == "Source")
        self.assertEqual(row["target"], "https://example.test/lesson")
        self.assertEqual(row["externalHost"], "example.test")
        edge = next(edge for edge in result["graph"]["edges"] if edge["action"] == row["id"])
        self.assertIsNotNone(edge["to"])

    def test_given_typed_link_inputs_when_forwarded_then_only_a_fixed_authority_is_mapped(self) -> None:
        self.write("app/index.tsx", """
            import { Linking } from 'react-native';
            declare const lesson: { url: `https://example.test/${string}` };
            declare const unchecked: { url: `https://example.test${string}` };
            function LinkControl({ url, testID }: { url: string; testID: string }) {
              return <Pressable testID={testID} onPress={() => void Linking.openURL(url)} />;
            }
            export default function Home() {
              return <>
                <LinkControl testID="Lesson" url={lesson.url} />
                <LinkControl testID="Unchecked" url={unchecked.url} />
              </>;
            }
        """)
        result = self.analyze()
        actions = {row["selector"]["value"]: row for row in result["interactions"]}
        self.assertEqual(actions["Lesson"].get("externalHost"), "example.test")
        self.assertIsNone(actions["Lesson"]["target"])
        self.assertNotIn("externalHost", actions["Unchecked"])
        edges = {edge["action"]: edge for edge in result["graph"]["edges"]}
        self.assertEqual(edges[actions["Lesson"]["id"]]["resolution"], "conditional")
        self.assertIsNone(edges[actions["Unchecked"]["id"]]["to"])

    def test_given_scroll_handlers_when_mapped_then_only_react_ref_writes_are_recognized(self) -> None:
        self.write("app/index.tsx", """
            import React, { useRef as createRef } from 'react';
            export default function Home() {
              const follow = createRef(true);
              const offset = React.useRef(0);
              const ordinary = { current: 0 };
              return <>
                <ScrollView testID="Chat" onScroll={(event) => {
                    if (enabled) follow.current = event.nativeEvent.contentOffset.y <= 32;
                }} />
                <ScrollView testID="Chips" onScroll={(event) => { offset.current = event.nativeEvent.contentOffset.x; }} />
                <ScrollView testID="Unrelated" onScroll={() => { ordinary.current = 1; }} />
              </>;
            }
        """)
        result = self.analyze()
        actions = {row["selector"]["value"]: row for row in result["interactions"]}
        self.assertEqual(actions["Chat"]["stateEffect"]["storage"], "ref")
        self.assertEqual(actions["Chat"]["stateEffect"]["state"], "follow")
        self.assertIn({"expression": "enabled", "when": True}, actions["Chat"]["conditions"])
        self.assertEqual(actions["Chips"]["stateEffect"]["value"]["expression"], "event.nativeEvent.contentOffset.x")
        self.assertNotIn("stateEffect", actions["Unrelated"])
        edges = {edge["action"]: edge for edge in result["graph"]["edges"]}
        nodes = {node["id"]: node for node in result["graph"]["nodes"]}
        self.assertEqual(nodes[edges[actions["Chat"]["id"]]["to"]]["state"]["kind"], "ref")
        self.assertIsNone(edges[actions["Unrelated"]["id"]]["to"])

    def test_given_a_ref_added_to_a_handler_when_mapped_then_existing_effect_ids_still_point_to_their_outcomes(self) -> None:
        fixture = """
            import { useRef, useState } from 'react';
            export default function Home() {
              const exiting = useRef(false);
              const [page, setPage] = useState('detail');
              return <Header testID="Back" onBack={() => { setPage('overview'); }} />;
            }
        """
        self.write("app/index.tsx", fixture)
        original = self.analyze()
        self.write("app/index.tsx", fixture.replace("setPage('overview');", "exiting.current = true; setPage('overview');"))
        mapped = self.analyze()
        old_destinations = {edge["action"]: edge["to"] for edge in original["graph"]["edges"]}
        new_destinations = {edge["action"]: edge["to"] for edge in mapped["graph"]["edges"]}
        self.assertEqual({key: new_destinations[key] for key in old_destinations}, old_destinations)
        self.assertTrue(any(row.get("stateEffect", {}).get("state") == "exiting" for row in mapped["interactions"]))

    def test_given_a_router_back_when_mapped_then_the_destination_depends_on_history(self) -> None:
        self.write("app/index.tsx", """
            export default function Home() {
              return <>
                <Header testID="Known" onBack={() => router.back()} />
                <Header testID="Unknown" onBack={externalCallback} />
              </>;
            }
        """)
        mapped = self.analyze()
        actions = {row["selector"]["value"]: row for row in mapped["interactions"]}
        edges = {row["action"]: row for row in mapped["graph"]["edges"]}
        nodes = {row["id"]: row for row in mapped["graph"]["nodes"]}
        known = edges[actions["Known"]["id"]]
        self.assertEqual(known["resolution"], "conditional")
        self.assertEqual(nodes[known["to"]]["state"]["kind"], "history")
        self.assertIsNone(edges[actions["Unknown"]["id"]]["to"])

    def test_given_a_sheet_reads_hook_state_through_props_when_mapped_then_revealing_writes_link(self) -> None:
        self.write("app/index.tsx", """
            function useConsole() {
              const [open, setOpen] = useState(false);
              return { open, reveal: () => setOpen(true), hide: () => setOpen(false) };
            }
            function Console({ state }: { state: ReturnType<typeof useConsole> }) {
              return <PageSheet testID="Console" open={state.open} onClose={state.hide} />;
            }
            export default function Home() {
              const state = useConsole();
              return <>
                <Button testID="OpenConsole" onPress={state.reveal} />
                <Console state={state} />
              </>;
            }
        """)
        mapped = self.analyze()
        overlay = next(branch for branch in mapped["renderBranches"]
                       if branch["selector"]["value"] == "Console")
        actions = {action["id"]: action for action in mapped["interactions"]}
        triggers = [actions[trigger]["selector"]["value"] for edge in mapped["graph"]["renderEdges"]
                    if edge["branch"] == overlay["id"] for trigger in edge["triggers"]]
        self.assertEqual(triggers, ["OpenConsole"])

    def test_given_state_selected_panes_when_mapped_then_tab_writes_reveal_the_matching_pane(self) -> None:
        self.write("app/index.tsx", """
            export default function Home({ theme, preferLesson }) {
              const [tab, setTab] = useState('problem');
              const items = [{ value: 'lesson' }, { value: 'problem' }] as const;
              return <>
                <Button testID="PickLesson" onPress={() => setTab('lesson')} />
                <Button testID="PickProblem" onPress={() => setTab('problem')} />
                <Button testID="PickPreferred" onPress={() => setTab(preferLesson ? 'lesson' : 'problem')} />
                <Button testID="PickAlgebra" onPress={() => setTab(false ? 'lesson' : 'algebra')} />
                <Tabs testID="DirectTabs" tabs={items} onValueChange={setTab} />
                <Tabs testID="ValidatedTabs" tabs={items} onValueChange={value => setTab(allowed(value) ? value : 'problem')} />
                {tab === 'lesson' ? <Lesson testID="LessonPane" /> : <Problem testID="ProblemPane">
                  {theme === 'dark' && <Backdrop testID="ProblemDecoration" />}
                </Problem>}
                {theme === 'dark' && <Backdrop testID="ThemeDecoration" />}
              </>;
            }
        """)
        result = self.analyze()
        actions = {action["id"]: action for action in result["interactions"]}
        panes = {row["selector"]["value"]: row for row in result["renderBranches"]}
        self.assertNotIn("ThemeDecoration", panes)
        self.assertNotIn("ProblemDecoration", panes)
        tabs = {"DirectTabs", "ValidatedTabs"}
        for pane, expected, when in (("LessonPane", {"PickLesson", "PickPreferred"} | tabs, True),
                                     ("ProblemPane", {"PickProblem", "PickPreferred", "PickAlgebra"} | tabs, False)):
            branch = panes[pane]
            self.assertEqual(branch["status"], "selection")
            self.assertEqual(branch["conditions"], [{"expression": "tab === 'lesson'", "when": when}])
            triggers = [trigger for edge in result["graph"]["renderEdges"] if edge["branch"] == branch["id"]
                        for trigger in edge["triggers"]]
            self.assertEqual({actions[trigger]["selector"]["value"] for trigger in triggers}, expected)

    def test_given_external_links_when_mapped_then_known_hosts_are_distinct_from_unknown_targets(self) -> None:
        self.write("urls.ts", """
            export const repository = 'https://code.example.com/project';
            const branch = 'main';
            export const source = `${repository}/blob/${branch}`;
            export const licence = `${source}/LICENSE`;
        """)
        self.write("app/index.tsx", """
            import { Linking } from 'react-native';
            import { repository, licence } from '../urls';
            const article = slug => `https://docs.example.com/articles/${slug}/`;
            export default function Home({ slug, destination, hostname }) {
              const choose = (name: string) => {
                if (name === 'External') Linking.openURL('https://store.example.com');
                else router.push('/catalog');
              };
              return <>
                <Link testID="Guides" href="https://docs.example.com/guides" />
                <Link testID="Article" href={`${article(slug)}comments`} />
                <Button testID="Store" onPress={() => Linking.openURL('https://store.example.com')} />
                <Button testID="Licence" onPress={() => Linking.openURL(licence)} />
                <Button testID="RepositoryFile" onPress={() => Linking.openURL(`${repository}/${slug}`)} />
                <Button testID="Catalog" onPress={() => choose('Catalog')} />
                <Button testID="Custom" onPress={() => Linking.openURL(destination)} />
                <Button testID="Shadowed" onPress={() => {
                  const Linking = { openURL: value => value };
                  Linking.openURL('https://local-method.example.com');
                }} />
                <Link testID="DynamicHost" href={`https://docs${hostname}/articles`} />
              </>;
            }
        """)
        self.write("app/catalog.tsx", 'export default function Catalog() { return <View />; }')
        result = self.analyze()
        actions = {action["selector"]["value"]: action for action in result["interactions"]}
        edges = {edge["action"]: edge for edge in result["graph"]["edges"]}
        nodes = {node["id"]: node for node in result["graph"]["nodes"]}
        for control, host, resolution in (("Guides", "docs.example.com", "resolved"),
                                           ("Article", "docs.example.com", "conditional"),
                                           ("Licence", "code.example.com", "resolved"),
                                           ("RepositoryFile", "code.example.com", "conditional"),
                                           ("Store", "store.example.com", "resolved")):
            edge = edges[actions[control]["id"]]
            self.assertEqual(nodes[edge["to"]]["state"]["kind"], "external")
            self.assertEqual(nodes[edge["to"]]["state"]["host"], host)
            self.assertEqual(edge["resolution"], resolution)
        self.assertEqual(actions["Licence"]["target"], "https://code.example.com/project/blob/main/LICENSE")
        self.assertIsNone(actions["RepositoryFile"]["target"])
        for control in ("Custom", "DynamicHost", "Shadowed"):
            self.assertIsNone(edges[actions[control]["id"]]["to"])
        targets = {nodes[edges[action["id"]]["to"]]["route"] for action in result["interactions"]
                   if action["selector"]["value"] == "Catalog"}
        self.assertEqual(targets, {"/catalog"})

    def test_given_conditional_destinations_when_mapped_then_known_branches_keep_their_guards(self) -> None:
        route = self.write("app/index.tsx", """
            export default function Home({ ready, href, recent }) {
              return <Pressable testID="Continue" onPress={() => router.push(href)} />;
            }
        """)
        for path in ("app/recent.tsx", "app/catalog.tsx"):
            self.write(path, 'export default function Detail() { return <View />; }')
        original = self.analyze()["interactions"][0]["id"]
        route.write_text("""
            export default function Home({ ready, href, recent }) {
              return <Pressable testID="Continue" onPress={() =>
                router.push({ pathname: ready ? (recent ? '/recent' : '/catalog') : href })} />;
            }
        """, encoding="utf-8")
        result = self.analyze()
        actions = {action["target"]: action for action in result["interactions"]}
        self.assertEqual(actions["/recent"]["id"], original)
        self.assertEqual(actions["/recent"]["conditions"], [
            {"expression": "ready", "when": True}, {"expression": "recent", "when": True},
        ])
        self.assertEqual(actions["/catalog"]["conditions"][-1], {"expression": "recent", "when": False})
        self.assertEqual(actions[None]["conditions"], [{"expression": "ready", "when": False}])
        self.assertEqual(actions[None]["targetExpression"], "href")
        edges = {edge["action"]: edge for edge in result["graph"]["edges"]}
        self.assertEqual(edges[actions["/catalog"]["id"]]["resolution"], "conditional")
        self.assertIsNone(edges[actions[None]["id"]]["to"])

    def test_given_a_filter_and_unknown_handler_when_mapped_then_graph_separates_their_outcomes(self) -> None:
        self.write("app/index.tsx", """
            export default function Home() {
              const [query, setQuery] = useState('');
              const [tab, setTab] = React.useState('all');
              return <>
                <Search testID="Search" onChangeText={setQuery} />
                <FilterButton testID="SavedTab" onPress={() => setTab('saved')} />
                <Pressable testID="Refresh" onPress={refreshRemoteData} />
              </>;
            }
        """)

        result = self.analyze()
        actions = {action["selector"]["value"]: action for action in result["interactions"]}
        nodes = {node["id"]: node for node in result["graph"]["nodes"]}
        edges = {edge["action"]: edge for edge in result["graph"]["edges"]}
        search = nodes[edges[actions["Search"]["id"]]["to"]]
        saved = nodes[edges[actions["SavedTab"]["id"]]["to"]]
        refresh = edges[actions["Refresh"]["id"]]

        self.assertEqual(search["route"], "/")
        self.assertEqual(search["state"]["label"], "query")
        self.assertEqual(search["state"]["value"], {"kind": "input"})
        self.assertEqual(saved["route"], "/")
        self.assertEqual(saved["state"]["value"], {"kind": "literal", "value": "saved"})
        self.assertIsNone(refresh["to"])
        self.assertEqual(refresh["resolution"], "unresolved")
        self.assertEqual(actions["Refresh"]["handlerExpression"], "refreshRemoteData")
        self.assertEqual(nodes[refresh["from"]]["route"], "/")

    def test_given_operations_destructured_from_a_zustand_store_when_mapped_then_their_writes_follow_the_controls(self) -> None:
        self.write("app/index.tsx", """
            import { create } from 'zustand';
            const usePlan = create((set) => ({
              plans: {},
              move: (id: string, direction: number) => {
                set((state) => ({ plans: moveStep(state.plans, id, direction) }));
              },
            }));
            declare function useUnrelated(): { move(id: string): void };
            export default function Home({ id }: { id: string }) {
              const { move: moveSelected } = usePlan();
              const { move: moveUnknown } = useUnrelated();
              return <>
                <Button testID="MoveUp" onPress={() => moveSelected(id, -1)} />
                <Button testID="MoveDown" onPress={() => moveSelected(id, 1)} />
                <Button testID="Other" onPress={() => moveUnknown(id)} />
              </>;
            }
        """)
        mapped = self.analyze()
        actions = {row["selector"]["value"]: row for row in mapped["interactions"]}
        for control, direction in (("MoveUp", "-1"), ("MoveDown", "1")):
            effect = actions[control]["stateEffect"]
            self.assertEqual((effect["store"], effect["operation"], effect["state"]), ("usePlan", "move", "plans"))
            self.assertEqual(effect["value"]["expression"], "moveStep(state.plans, id, direction)")
            self.assertEqual(effect["storeArguments"], ["id", direction])
        self.assertEqual(actions["Other"]["resolution"], "unresolved")

    def test_given_a_zustand_preference_when_mapped_then_edge_names_the_written_store_field(self) -> None:
        self.write("preferences.ts", """
            import { create } from 'zustand';
            export const usePreferences = create<Preferences>()((set) => ({
              mode: 'all',
              setMode: (mode) => set({ mode }),
              reset: () => set((state) => ({ mode: 'all', visits: state.visits + 1 })),
            }));
        """)
        self.write("app/index.tsx", """
            import { usePreferences } from '../preferences';
            export default function Home() {
              const setMode = usePreferences((state) => state.setMode);
              return <>
                <Button testID="Favorites" onPress={() => setMode('favorites')} />
                <Button testID="Reset" onPress={() => usePreferences.getState().reset()} />
              </>;
            }
        """)

        records = self.analyze()
        by_label = {
            label: [action["stateEffect"] for action in records["interactions"] if action["selector"]["value"] == label]
            for label in ("Favorites", "Reset")
        }
        favorites = by_label["Favorites"][0]
        self.assertEqual(favorites["state"], "mode")
        self.assertEqual(favorites["storage"], "zustand")
        self.assertEqual(favorites["store"], "usePreferences")
        self.assertEqual(favorites["operation"], "setMode")
        self.assertEqual(favorites["value"], {"kind": "literal", "value": "favorites"})
        reset = {effect["state"]: effect for effect in by_label["Reset"]}
        self.assertEqual(reset["mode"]["binding"], favorites["binding"])
        self.assertEqual(reset["visits"]["value"], {"kind": "expression", "expression": "state.visits + 1"})

    def test_given_a_composed_gesture_when_mapped_then_it_keeps_its_enabled_guard_and_effect(self) -> None:
        self.write("app/index.tsx", """
            export default function Home() {
              const [dragged, setDragged] = useState(false);
              const position = useSharedValue(0);
              const pan = Gesture.Pan().enabled(canDrag)
                .onUpdate((event) => { position.value = event.translationX; })
                .onEnd(() => setDragged(true));
              const tap = Gesture.Tap().onEnd(() => externalAction());
              return <GestureDetector gesture={Gesture.Simultaneous(pan, tap)}>
                <Animated.View testID="Mascot" />
              </GestureDetector>;
            }
        """)

        result = self.analyze()
        gestures = {row["event"]: row for row in result["interactions"]}
        pan = gestures["gesture-pan:onEnd"]
        tap = gestures["gesture"]
        self.assertEqual(pan["selector"], {"strategy": "id", "value": "Mascot"})
        self.assertEqual(pan["conditions"], [{"expression": "canDrag", "when": True}])
        self.assertEqual(pan["stateEffect"]["state"], "dragged")
        movement = gestures["gesture-pan:onUpdate"]
        self.assertEqual(movement["stateEffect"]["storage"], "animated")
        self.assertEqual(movement["stateEffect"]["value"]["expression"], "event.translationX")
        self.assertEqual(tap["action"], "gesture-tap")
        self.assertEqual(tap["resolution"], "unresolved")

    def test_given_a_selected_store_status_when_mapped_then_only_writes_to_that_store_link_the_view(self) -> None:
        self.write("app/index.tsx", """
            import { create } from 'zustand';
            const usePrimary = create(set => ({ status: 'pending', finish: () => set({status: 'ready'}) }));
            const useSecondary = create(set => ({ status: 'pending', finish: () => set({status: 'ready'}) }));
            export default function Home() {
              const status = usePrimary(state => state.status);
              const finish = usePrimary(state => state.finish);
              const finishSecondary = useSecondary(state => state.finish);
              return <>
                <Pressable testID="Finish" onPress={finish} />
                <Pressable testID="FinishSecondary" onPress={finishSecondary} />
                {status === 'ready' && <View testID="Ready" />}
              </>;
            }
        """)
        result = self.analyze()
        branch = next(row for row in result["renderBranches"] if row["selector"]["value"] == "Ready")
        self.assertEqual(branch["status"], "success")
        triggers = [trigger for edge in result["graph"]["renderEdges"] if edge["branch"] == branch["id"]
                    for trigger in edge["triggers"]]
        actions = {action["id"]: action for action in result["interactions"]}
        self.assertEqual([actions[trigger]["selector"]["value"] for trigger in triggers], ["Finish"])

    def test_given_conditional_views_when_mapped_then_writes_link_to_matching_render_branches(self) -> None:
        self.write("app/index.tsx", """
            export default function Home() {
              const [phase, setPhase] = useState('empty');
              const [actionError, setActionError] = useState('');
              const error = actionError || remoteError;
              return <>
                <Button testID="Run" onPress={() => setPhase('loading')} />
                <Button testID="Finish" onPress={() => setPhase('success')} />
                <Button testID="Fail" onPress={() => setActionError('Failed to finish')} />
                {error && <ErrorView testID="ActionError" />}
                {phase === 'loading' && <Spinner testID="Loading" />}
                {phase === 'empty' && <EmptyView testID="Empty" />}
                {phase === 'error' && <ErrorView testID="Error" />}
                {report.status === 'unreachable' && <Button testID="ReportUnreachable" onPress={retryReport} />}
                {phase === 'success' && <Results testID="Success" />}
                {phase !== 'loading' && <View testID="Idle" />}
                {!rows.length && <View testID="NoRows" />}
              </>;
            }
        """)

        result = self.analyze()
        actions = {action["selector"]["value"]: action for action in result["interactions"]}
        branches = {state["selector"]["value"]: state for state in result["renderBranches"]}
        self.assertEqual({name: row["status"] for name, row in branches.items()}, {
            "Loading": "loading", "Empty": "empty", "Error": "error", "ActionError": "error",
            "ReportUnreachable": "error", "Success": "success", "NoRows": "empty", "Idle": "selection",
        })
        linked = {edge["branch"]: edge["triggers"] for edge in result["graph"]["renderEdges"] if edge["triggers"]}
        self.assertEqual(linked, {
            branches["Loading"]["id"]: [actions["Run"]["id"]],
            branches["Success"]["id"]: [actions["Finish"]["id"]],
            branches["Idle"]["id"]: [actions["Finish"]["id"]],
            branches["ActionError"]["id"]: [actions["Fail"]["id"]],
        })
        self.assertEqual(branches["Loading"]["conditions"], [{"expression": "phase === 'loading'", "when": True}])
        origins = {edge["action"]: edge["from"] for edge in result["graph"]["edges"]}
        nodes = {node["id"]: node["state"] for node in result["graph"]["nodes"]}
        self.assertEqual(nodes[origins[actions["ReportUnreachable"]["id"]]], {
            "kind": "render", "branch": branches["ReportUnreachable"]["id"], "status": "error",
        })
        self.assertEqual(nodes[origins[actions["Run"]["id"]]], {"kind": "base"})

    def test_given_early_returns_when_mapped_then_later_actions_require_the_fallthrough(self) -> None:
        self.write("app/index.tsx", """
            export default function Home() {
              const openSettings = () => {
                if (needsLogin) {
                  router.push('/login');
                  return;
                }
                if (trackClicks) recordClick();
                router.push('/settings');
              };
              if (isLoading) return <Spinner testID="Loading" />;
              if (hasError) {
                return <ErrorView testID="Error" />;
              }
              return <Button testID="Settings" onPress={openSettings} />;
            }
        """)

        result = self.analyze()
        routes = {row["target"]: row["conditions"] for row in result["interactions"]}
        screen_ready = [{"expression": "isLoading", "when": False}, {"expression": "hasError", "when": False}]
        self.assertEqual(routes["/login"], [*screen_ready, {"expression": "needsLogin", "when": True}])
        self.assertEqual(routes["/settings"], [*screen_ready, {"expression": "needsLogin", "when": False}])

    def test_given_literal_sidebar_destinations_when_mapped_then_shared_handler_keeps_only_possible_targets(self) -> None:
        self.write("app/index.tsx", """
            export default function Home() {
              const open = useCallback((href: string, alreadyThere: boolean) => {
                if (alreadyThere) return;
                if (href === '/settings') router.push({ pathname: '/settings' });
                else router.replace(href as Href);
              }, []);
              const openDynamic = (href: string) => {
                if (useSettings) href = '/settings';
                router.replace(href as Href);
              };
              return <>
                <Button testID="Coding" onPress={() => open('/coding-agent', false)} />
                <Button testID="Settings" onPress={() => open('/settings', false)} />
                <Button testID="Either" onPress={() => {
                  if (useSettings) open('/settings', false);
                  else open('/coding-agent', false);
                }} />
                <Button testID="Dynamic" onPress={() => openDynamic('/coding-agent')} />
              </>;
            }
        """)

        result = self.analyze()
        targets = {control: {row["target"] for row in result["interactions"] if row["selector"]["value"] == control}
                   for control in ("Coding", "Settings", "Either")}
        self.assertEqual(targets, {
            "Coding": {"/coding-agent"}, "Settings": {"/settings"}, "Either": {"/settings", "/coding-agent"},
        })
        dynamic = next(row for row in result["interactions"] if row["selector"]["value"] == "Dynamic")
        self.assertIsNone(dynamic["target"])
        self.assertEqual(dynamic["targetExpression"], "href")
