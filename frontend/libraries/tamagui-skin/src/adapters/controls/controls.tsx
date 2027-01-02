import type { ComponentProps } from 'react';
import type { BadgeProps, ButtonLook, ButtonProps, IconButtonProps, NoticeProps, SeparatorProps, SpinnerProps, SwitchProps, TextareaProps, TextFieldProps } from '@lib/skin';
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

// Only what the screen named is handed on: an undefined prop would replace the design system's own default.
function buttonLook(look: ButtonLook | undefined) {
  if (!look) return {};
  const named = {
    height: look.height,
    minW: look.minWidth,
    px: look.paddingHorizontal,
    rounded: look.radius,
    gap: look.gap,
    fontSize: look.fontSize,
    fontWeight: look.fontWeight,
    color: look.color,
    iconSize: look.iconSize,
    iconFilled: look.iconFilled,
    iconSystemSymbol: look.systemSymbol,
    glass: look.glass,
    hitSlop: look.hitSlop,
    style: look.style,
  };
  // the contract names a platform symbol and a color as text; the design system checks both itself
  return Object.fromEntries(Object.entries(named).filter(([, value]) => value !== undefined)) as Partial<ComponentProps<typeof DesignButton>>;
}

export function Button(props: ButtonProps) {
  // a plain action that discards keeps its plain look: only its words are red
  const plainDanger = props.emphasis === 'plain' && props.tone === 'danger';
  return (
    <DesignButton
      variant={plainDanger ? 'ghost' : props.tone === 'danger' ? 'destructive' : props.emphasis === 'primary' || props.selected ? 'default' : props.emphasis === 'plain' ? 'link' : props.emphasis === 'secondary' ? 'secondary' : props.emphasis === 'success' ? 'success' : 'outline'}
      {...(props.selected === undefined ? {} : { role: 'radio' as const, 'aria-checked': props.selected })}
      {...(props.icon ? { icon: glyph(props.icon) } : {})}
      {...(props.size === 'regular' ? {} : { size: props.emphasis === 'plain' ? '2' : '3' })}
      {...(props.accessibilityLabel ? { accessibilityLabel: props.accessibilityLabel } : {})}
      {...(props.shape === 'pill' ? { rounded: '10' as const } : {})}
      {...buttonLook(props.look)}
      disabled={props.disabled}
      onPress={props.onPress}
      testID={props.testID}
    >
      {plainDanger ? <DesignText color="red10">{props.label}</DesignText> : props.label}
    </DesignButton>
  );
}

export function Spinner(props: SpinnerProps) {
  return <DesignSpinner accessibilityLabel={props.accessibilityLabel} {...(props.size ? { size: props.size } : {})} testID={props.testID} />;
}

export function Switch(props: SwitchProps) {
  return (
    <DesignSwitch
      value={props.value}
      onValueChange={props.onValueChange}
      accessibilityLabel={props.accessibilityLabel}
      {...(props.onColor ? { trackColor: { true: props.onColor } } : {})}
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
      // The web input hides its value only by its type; the native one, given a keyboard type, only by this flag.
      type={props.secure ? 'password' : undefined}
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
      {...(props.iconSize ? { iconSize: props.iconSize } : {})}
      {...(props.systemSymbol ? { iconSystemSymbol: props.systemSymbol as ComponentProps<typeof DesignIconButton>['iconSystemSymbol'] } : {})}
      {...(props.surfaceColor ? { bg: props.surfaceColor as ComponentProps<typeof DesignIconButton>['bg'] } : {})}
      {...buttonLook(props.look)}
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
  return <DesignSeparator borderColor="border-color" mb={space(props.marginBottom)} testID={props.testID} />;
}

export function Textarea(props: TextareaProps) {
  return (
    <DesignTextarea
      value={props.value}
      onChangeText={props.onChangeText}
      placeholder={props.placeholder}
      placeholderTextColor="color10"
      aria-label={props.accessibilityLabel ?? props.placeholder}
      {...(props.rows ? { numberOfLines: props.rows } : {})}
      editable={!props.disabled}
      testID={props.testID}
    />
  );
}
