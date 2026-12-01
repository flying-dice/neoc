import Framework7 from 'framework7/lite'
import Actions from 'framework7/components/actions'
import Dialog from 'framework7/components/dialog'
import Input from 'framework7/components/input'
import Panel from 'framework7/components/panel'
import Popover from 'framework7/components/popover'
import Popup from 'framework7/components/popup'
import Preloader from 'framework7/components/preloader'
import Searchbar from 'framework7/components/searchbar'
import Toast from 'framework7/components/toast'
import Framework7Svelte from 'framework7-svelte'
import { mount } from 'svelte'
// Framework7's styles (its core and the components the page uses) and its icon font load here, in this app's own frame,
// and nowhere else.
import 'framework7/css'
import 'framework7/components/actions/css'
import 'framework7/components/chip/css'
import 'framework7/components/dialog/css'
import 'framework7/components/input/css'
import 'framework7/components/panel/css'
import 'framework7/components/popover/css'
import 'framework7/components/popup/css'
import 'framework7/components/preloader/css'
import 'framework7/components/searchbar/css'
import 'framework7/components/toast/css'
import 'framework7-icons/css/framework7-icons.css'
import App from './App.svelte'

Framework7.use([Actions, Dialog, Input, Panel, Popover, Popup, Preloader, Searchbar, Toast])
// the plugin takes the theme too (its typing does not say so): the iOS theme, on every device
const use = Framework7.use.bind(Framework7) as (plugin: unknown, params: { theme: 'ios' }) => void
use(Framework7Svelte, { theme: 'ios' })

// A normal Vite page: it starts itself, in the root element of `index.html`.
const root = document.getElementById('root')
if (root) mount(App, { target: root })
