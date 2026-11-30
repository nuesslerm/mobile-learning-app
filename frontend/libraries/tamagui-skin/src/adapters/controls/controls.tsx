import type { BadgeProps, ButtonProps, IconButtonProps, NoticeProps, SeparatorProps, SpinnerProps, SwitchProps, TextareaProps, TextFieldProps } from '@lib/skin';
import {
  Admonition,
  Badge as DesignBadge,
  Button as DesignButton,
  IconButton as DesignIconButton,
  Separator as DesignSeparator,
  Spinner as DesignSpinner,
  Switch as DesignSwitch,
  Text as DesignText,
  Textarea as DesignTextarea,
  TextField as DesignTextField,
} from '@lib/tamagui-design-system';

import { space } from '../layout/layout';

import { glyph } from './icon';

const ICON_BUTTON_VARIANTS = { primary: 'default', secondary: 'secondary', outline: 'outline', ghost: 'ghost' } as const;
const BADGE_VARIANTS = { neutral: 'default', accent: 'primary', muted: 'secondary', success: 'success', warning: 'warning', danger: 'destructive', outline: 'outline' } as const;

export function Button(props: ButtonProps) {
  // a plain action that discards keeps its plain look: only its words are red
  const plainDanger = props.emphasis === 'plain' && props.tone === 'danger';
  return (
    <DesignButton
      variant={plainDanger ? 'ghost' : props.tone === 'danger' ? 'destructive' : props.emphasis === 'primary' || props.selected ? 'default' : props.emphasis === 'plain' ? 'link' : 'outline'}
      {...(props.selected === undefined ? {} : { role: 'radio' as const, 'aria-checked': props.selected })}
      {...(props.icon ? { icon: glyph(props.icon) } : {})}
      {...(props.size === 'regular' ? {} : { size: props.emphasis === 'plain' ? '2' : '3' })}
      {...(props.accessibilityLabel ? { accessibilityLabel: props.accessibilityLabel } : {})}
      disabled={props.disabled}
      onPress={props.onPress}
      testID={props.testID}
    >
      {plainDanger ? <DesignText color="red10">{props.label}</DesignText> : props.label}
    </DesignButton>
  );
}

export function Spinner(props: SpinnerProps) {
  return <DesignSpinner accessibilityLabel={props.accessibilityLabel} />;
}

export function Switch(props: SwitchProps) {
  return (
    <DesignSwitch
      value={props.value}
      onValueChange={props.onValueChange}
      accessibilityLabel={props.accessibilityLabel}
      disabled={props.disabled}
      testID={props.testID ?? 'skin-switch'}
    />
  );
}

export function TextField(props: TextFieldProps) {
  return (
    <DesignTextField
      label={props.label}
      maxLength={props.maxLength}
      value={props.value}
      onChangeText={props.onChangeText}
      placeholder={props.placeholder}
      placeholderTextColor="color10"
      aria-label={props.accessibilityLabel ?? props.placeholder}
      autoFocus={props.autoFocus}
      autoCapitalize="none"
      autoCorrect={false}
      keyboardType={props.keyboard === 'url' ? 'url' : 'default'}
      secureTextEntry={props.secure}
      onSubmitEditing={props.onSubmit}
      testID={props.testID ?? 'skin-text-field'}
    />
  );
}

export function Notice(props: NoticeProps) {
  return (
    <Admonition variant="warning" testID="skin-notice" mx="3" my="2-5" role="alert" aria-live="polite">
      <Admonition.Title>{props.title}</Admonition.Title>
      <Admonition.Body>{props.detail}</Admonition.Body>
      <Admonition.Action>
        <DesignButton variant="outline" size="3" self="flex-start" onPress={props.onAction}>
          {props.actionLabel}
        </DesignButton>
      </Admonition.Action>
    </Admonition>
  );
}

export function IconButton(props: IconButtonProps) {
  return (
    <DesignIconButton
      icon={glyph(props.icon)}
      variant={ICON_BUTTON_VARIANTS[props.variant ?? 'ghost']}
      {...(props.size === 'sm' ? { size: '3' } : {})}
      {...(props.tone === 'danger' ? { iconColor: 'red10' } : {})}
      accessibilityLabel={props.accessibilityLabel}
      disabled={props.disabled}
      onPress={props.onPress}
      testID={props.testID}
    />
  );
}

export function Badge(props: BadgeProps) {
  return (
    <DesignBadge variant={BADGE_VARIANTS[props.tone ?? 'neutral']} testID={props.testID}>
      {props.label}
    </DesignBadge>
  );
}

export function Separator(props: SeparatorProps) {
  return <DesignSeparator mb={space(props.marginBottom)} testID={props.testID} />;
}

export function Textarea(props: TextareaProps) {
  return (
    <DesignTextarea
      value={props.value}
      onChangeText={props.onChangeText}
      placeholder={props.placeholder}
      aria-label={props.accessibilityLabel ?? props.placeholder}
      {...(props.rows ? { numberOfLines: props.rows } : {})}
      editable={!props.disabled}
      testID={props.testID}
    />
  );
}
