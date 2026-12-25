import { Route, Routes } from 'react-router';
import { AdminHomePage } from '../features/admin/AdminHomePage';
import { GiftIdeaFormPage } from '../features/admin/GiftIdeaFormPage';
import { GiftIdeasPage } from '../features/admin/GiftIdeasPage';
import { KeywordsPage } from '../features/admin/KeywordsPage';
import { PlaceFormPage } from '../features/admin/PlaceFormPage';
import { PlacesPage } from '../features/admin/PlacesPage';
import { UnrecognizedKeywordsPage } from '../features/admin/UnrecognizedKeywordsPage';
import { ForgotPasswordPage } from '../features/auth/pages/ForgotPasswordPage';
import { ResetPasswordPage } from '../features/auth/pages/ResetPasswordPage';
import { SignInPage } from '../features/auth/pages/SignInPage';
import { SignUpPage } from '../features/auth/pages/SignUpPage';
import { CouplePage } from '../features/couple/CouplePage';
import { LinkPage } from '../features/couple/LinkPage';
import { DatePlanPage } from '../features/date-plans/DatePlanPage';
import { DatePlansPage } from '../features/date-plans/DatePlansPage';
import { NewDatePlanPage } from '../features/date-plans/NewDatePlanPage';
import { HomePage } from '../features/home/HomePage';
import { PartnerNotesPage } from '../features/partner-notes/PartnerNotesPage';
import { SettingsPage } from '../features/settings/SettingsPage';
import { WishesPage } from '../features/wishes/WishesPage';
import { GuestOnly } from './guards/GuestOnly';
import { RequireAdmin } from './guards/RequireAdmin';
import { RequireAuth } from './guards/RequireAuth';
import { AppLayout } from './layout/AppLayout';
import { NotFoundPage } from './NotFoundPage';

export function AppRoutes() {
  return (
    <Routes>
      <Route element={<AppLayout />}>
        <Route element={<GuestOnly />}>
          <Route path="sign-in" element={<SignInPage />} />
          <Route path="sign-up" element={<SignUpPage />} />
        </Route>
        {/* Outside both guards: a reset link must work whether or not this
            browser is signed in, and its expired message links to
            forgot-password, which must not bounce a signed-in user home. */}
        <Route path="forgot-password" element={<ForgotPasswordPage />} />
        <Route path="reset-password" element={<ResetPasswordPage />} />
        <Route element={<RequireAuth />}>
          <Route index element={<HomePage />} />
          <Route path="settings" element={<SettingsPage />} />
          <Route path="couple" element={<CouplePage />} />
          {/* An anonymous visitor signs in or signs up first; `state.from`
              keeps `?code=` for the way back (P14). */}
          <Route path="link" element={<LinkPage />} />
          <Route path="partner-notes" element={<PartnerNotesPage />} />
          <Route path="wishes" element={<WishesPage />} />
          <Route path="date-plans" element={<DatePlansPage />} />
          <Route path="date-plans/new" element={<NewDatePlanPage />} />
          <Route path="date-plans/:id" element={<DatePlanPage />} />
          <Route element={<RequireAdmin />}>
            <Route path="admin" element={<AdminHomePage />} />
            <Route path="admin/keywords" element={<KeywordsPage />} />
            <Route
              path="admin/unrecognized-keywords"
              element={<UnrecognizedKeywordsPage />}
            />
            <Route path="admin/places" element={<PlacesPage />} />
            <Route path="admin/places/new" element={<PlaceFormPage />} />
            <Route path="admin/places/:id" element={<PlaceFormPage />} />
            <Route path="admin/gift-ideas" element={<GiftIdeasPage />} />
            <Route path="admin/gift-ideas/new" element={<GiftIdeaFormPage />} />
            <Route path="admin/gift-ideas/:id" element={<GiftIdeaFormPage />} />
          </Route>
        </Route>
        {/* Outside both guards: an unknown path never needs a session. */}
        <Route path="*" element={<NotFoundPage />} />
      </Route>
    </Routes>
  );
}
