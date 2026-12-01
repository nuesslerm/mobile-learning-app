import type {
  AdmonitionProps,
  CardContentProps,
  CardHeaderProps,
  CardProps,
  CodeBlockProps,
  DiffViewProps,
  InsetGroupProps,
  ListItemProps,
  MarkdownProps,
  StatTileProps,
} from '@lib/skin';
import {
  Admonition as DesignAdmonition,
  Card as DesignCard,
  CardContent as DesignCardContent,
  CardHeader as DesignCardHeader,
  CodeBlock as DesignCodeBlock,
  DiffView as DesignDiffView,
  InsetGroup as DesignInsetGroup,
  ListItem as DesignListItem,
  Markdown as DesignMarkdown,
  StatTile as DesignStatTile,
} from '@lib/tamagui-design-system';

import { glyph } from '../controls/icon';
import { space } from '../layout/layout';

export function Card(props: CardProps) {
  const gap = space(props.gap);
  return (
    <DesignCard tone={props.tone} {...(gap === undefined ? {} : { gap })} testID={props.testID}>
      {props.children}
    </DesignCard>
  );
}

export function CardHeader(props: CardHeaderProps) {
  return <DesignCardHeader>{props.children}</DesignCardHeader>;
}

export function CardContent(props: CardContentProps) {
  const gap = space(props.gap);
  return <DesignCardContent {...(gap === undefined ? {} : { gap })}>{props.children}</DesignCardContent>;
}

export function ListItem(props: ListItemProps) {
  return (
    <DesignListItem
      showChevron={props.showChevron}
      onPress={props.onPress}
      accessibilityLabel={props.accessibilityLabel}
      selected={props.selected}
      disabled={props.disabled}
      variant={props.variant}
      testID={props.testID}
    >
      {props.children}
    </DesignListItem>
  );
}

export function InsetGroup(props: InsetGroupProps) {
  return (
    <DesignInsetGroup surface={props.surface} inset={props.inset} separatorInset={props.separatorInset} testID={props.testID}>
      {props.children}
    </DesignInsetGroup>
  );
}

export function StatTile(props: StatTileProps) {
  return <DesignStatTile icon={glyph(props.icon)} value={props.value} label={props.label} />;
}

export function Admonition(props: AdmonitionProps) {
  return (
    <DesignAdmonition variant={props.variant} testID={props.testID}>
      {props.title ? <DesignAdmonition.Title>{props.title}</DesignAdmonition.Title> : null}
      {props.children ? <DesignAdmonition.Body>{props.children}</DesignAdmonition.Body> : null}
    </DesignAdmonition>
  );
}

export function CodeBlock(props: CodeBlockProps) {
  return <DesignCodeBlock code={props.code} title={props.title} language={props.language} onCopy={props.onCopy} testID={props.testID} />;
}

export function Markdown(props: MarkdownProps) {
  return <DesignMarkdown content={props.content} onCopyCode={props.onCopyCode} />;
}

export function DiffView(props: DiffViewProps) {
  return <DesignDiffView files={props.files} testID={props.testID} />;
}
