import { useState } from 'react';
import { Keyboard, View } from 'react-native';

import { useSkin } from '../../SkinContext';
import { useSkinTheme } from '../../SkinThemeContext';

const tabs = [
  { id: 'all', label: 'All' },
  { id: 'saved', label: 'Saved' },
] as const;

const rows = [
  { id: 'one', title: 'Search and sort' },
  { id: 'two', title: 'Working with arrays' },
];

export function CompactNavigationItem() {
  const skin = useSkin();
  const { compact } = useSkinTheme();
  const [query, setQuery] = useState('');
  const [tab, setTab] = useState<'all' | 'saved'>('all');
  const [selected, setSelected] = useState(rows[0].title);
  const [open, setOpen] = useState(false);
  const [page, setPage] = useState(0);

  return (
    <View style={{ backgroundColor: compact.background, flex: 1, minHeight: 310, borderRadius: 20, paddingTop: 8 }}>
      <skin.CompactHeader
        title={selected}
        onClose={() => {
          setSelected(rows[0].title);
          setQuery('');
        }}
      />
      <View style={{ paddingHorizontal: 16 }}>
        <skin.SearchPill
          value={query}
          onChangeText={setQuery}
          onSubmit={Keyboard.dismiss}
          testID="ShowcaseCompactSearch"
        />
      </View>
      <skin.CompactTabs
        items={tabs}
        value={tab}
        onChange={(next) => setTab(next as 'all' | 'saved')}
        testID="ShowcaseCompactTabs"
      />
      <View style={{ paddingHorizontal: 16 }}>
        {rows
          .filter(
            (row) =>
              row.title.toLowerCase().includes(query.toLowerCase()) &&
              (tab === 'all' || row.title === selected)
          )
          .map((row) => (
            <skin.DenseActionRow
              key={row.id}
              label={row.title}
              onPress={() => setSelected(row.title)}
              trailing={
                <skin.CompactIconButton
                  label={`Select ${row.title}`}
                  icon="ellipsis"
                  onPress={() => setSelected(row.title)}
                />
              }
            >
              <skin.PlacedText style={{ color: compact.foreground, fontWeight: '600' }}>
                {row.title}
              </skin.PlacedText>
              <skin.PlacedText style={{ color: compact.muted }}>
                Practice collection
              </skin.PlacedText>
            </skin.DenseActionRow>
          ))}
      </View>
      <skin.FloatingBar bottom={12}>
        <skin.FloatingSurface>
          <skin.PlacedText style={{ color: compact.foreground, paddingHorizontal: 6 }}>
            {selected}
          </skin.PlacedText>
        </skin.FloatingSurface>
        <skin.CompactIconButton
          label="Open page sheet"
          icon="play"
          emphasis
          onPress={() => {
            setPage(0);
            setOpen(true);
          }}
        />
      </skin.FloatingBar>
      {open ? (
        <skin.Sheet
          open
          onOpenChange={setOpen}
          snapPoints={[53]}
          appearance={{ cornerRadius: 30, floating: {} }}
          handleLabel="Close page sheet"
          testID="ShowcaseCompactPageSheet"
        >
          <skin.PlacedText
            style={{ color: compact.foreground, textAlign: 'center', fontWeight: '600', marginBottom: 16 }}
          >
            {rows[page].title}
          </skin.PlacedText>
          <skin.SheetPager
            page={page}
            onPageChange={setPage}
            pages={rows.map((row) => ({
              id: row.id,
              label: row.title,
              content: (
                <skin.PlacedText style={{ color: compact.foreground, paddingHorizontal: 20 }}>
                  {row.title}
                </skin.PlacedText>
              ),
            }))}
          />
        </skin.Sheet>
      ) : null}
    </View>
  );
}
