import { isTileMark, pickMarkClass, pickTileStyle, type TileMark } from "@glimstone/core";
import { BrandMark, ReadmeButton } from "@glimstone/solid";
import { For, Show } from "solid-js";
import { Glyph } from "./glyph.tsx";

export interface Choice { id: string; name: string; sub: string; group: string; mark: TileMark | string }

/** The big tiles of the picker window, inside this app's own window. */
export function Tiles(props: { groups: string[]; items: Choice[]; onPick: (id: string) => void; selected?: string | null }) {
  const markOf = (i: Choice) => (isTileMark(i.mark) ? <BrandMark svg={i.mark.svg} hover={i.mark.hover} /> : <Glyph name={i.mark as string} size={28} />);
  return (
    <div class="glim-pick-window tiles">
      <For each={props.groups}>
        {(group) => (
          <section class="glim-pick-section">
            <Show when={group}><h3 class="cap">{group}</h3></Show>
            <ul class="glim-provider-pick">
              <For each={props.items.filter((i) => i.group === group)}>
                {(i) => (
                  <li data-id={i.id} style={pickTileStyle(i.mark)}>
                    <ReadmeButton brand="house" parts={[{ name: i.name, sub: i.sub, onClick: () => props.onPick(i.id) }]} current={i.id === props.selected} mark={markOf(i)} markClass={pickMarkClass(i.mark)} />
                  </li>
                )}
              </For>
            </ul>
          </section>
        )}
      </For>
    </div>
  );
}

export const SearchField = (props: { label: string; hint: string; value: string; onChange: (v: string) => void }) => (
  <label class="field"><Glyph name="IconSearch" size={18} /><input type="search" aria-label={props.label} placeholder={props.hint} value={props.value} onInput={(e) => props.onChange(e.currentTarget.value)} /></label>
);
