// react-native-web ships no types; the stubs only render these primitives, so the props stay open.
declare module 'react-native-web' {
  import type { ComponentType } from 'react';

  type Primitive = ComponentType<any>;
  export const View: Primitive;
  export const Text: Primitive;
  export const ScrollView: Primitive;
  export const Image: Primitive;
  export const FlatList: Primitive;
  export const TextInput: Primitive;
  export const Pressable: Primitive;
}
